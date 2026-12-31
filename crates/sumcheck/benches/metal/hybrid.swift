// Standalone macOS benchmark bridge for public, deterministic fixtures.
// Only the queue and compiled pipelines survive across first bindings.
import Foundation
import Metal

private struct Engine {
    let queue: MTLCommandQueue
    let narrow: MTLComputePipelineState
    let wide: MTLComputePipelineState
}

private enum Status: Int32 {
    case success = 0, argument, state, device, pipeline, allocation, dispatch
}

// The driver calls serially. The lock also protects initialization and
// prevents concurrent C callers from overlapping command or buffer lifetimes.
private final class Host: @unchecked Sendable {
    private let lock = NSLock()
    private var engine: Engine?

    func access(_ body: (inout Engine?) -> Status) -> Int32 {
        lock.lock()
        defer { lock.unlock() }
        return autoreleasepool { body(&engine).rawValue }
    }
}

private let host = Host()

private func logLine(_ line: String) {
    FileHandle.standardError.write(Data((line + "\n").utf8))
}

private func fail(_ code: Status, _ reason: String) -> Status {
    logLine("kyet_hybrid: \(reason)")
    return code
}

private enum ShaderError: Error { case missingFold }

private func compile(_ device: MTLDevice, _ shader: String, _ bits: Int) throws
    -> MTLComputePipelineState {
    let start = DispatchTime.now().uptimeNanoseconds
    defer {
        let elapsed = DispatchTime.now().uptimeNanoseconds - start
        logLine("KYET_METAL_PIPELINE\(bits)_NS\t\(elapsed)")
    }
    let source = bits == 64 ? "#define USE_ULONG 1\n" + shader : shader
    let library = try device.makeLibrary(source: source, options: nil)
    guard let function = library.makeFunction(name: "fold") else { throw ShaderError.missingFold }
    return try device.makeComputePipelineState(function: function)
}

/// Compiles both fold kernels once. The caller supplies a trusted, terminated UTF-8 path.
@_cdecl("kyet_metal_init")
public func kyetMetalInit(_ path: UnsafePointer<CChar>?) -> Int32 {
    host.access { cached in
        guard cached == nil else { return fail(.state, "already initialized") }
        guard let path, let file = String(validatingCString: path), !file.isEmpty else {
            return fail(.argument, "expected a valid UTF-8 path to fold.metal")
        }
        let start = DispatchTime.now().uptimeNanoseconds
        guard let device = MTLCreateSystemDefaultDevice(), let queue = device.makeCommandQueue() else {
            return fail(.device, "Metal device or command queue unavailable")
        }
        let elapsed = DispatchTime.now().uptimeNanoseconds - start
        logLine("KYET_METAL_DEVICE\t\(device.name)")
        logLine("KYET_METAL_SETUP_NS\t\(elapsed)")
        do {
            let shader = try String(contentsOfFile: file, encoding: .utf8)
            let narrow = try compile(device, shader, 32)
            let wide = try compile(device, shader, 64)
            logLine("KYET_METAL_HAS64\t1")
            cached = Engine(queue: queue, narrow: narrow, wide: wide)
            return .success
        } catch {
            logLine("KYET_METAL_HAS64\t0")
            return fail(.pipeline, "both fold pipelines are required: \(error)")
        }
    }
}

/// Binds adjacent Binary64 pairs and writes native [constant, linear] words.
///
/// Both pointers must remain valid for wordCount words through return. The
/// caller flattens columns of even length. Metal uses fresh shared buffers
/// for each call. Success means the copy back into caller storage is complete.
@_cdecl("kyet_metal_fold")
public func kyetMetalFold(_ words: UnsafePointer<UInt64>?, _ output: UnsafeMutablePointer<UInt64>?,
                          _ wordCount: UInt, _ r0: UInt64, _ r1: UInt64, _ bits: UInt32) -> Int32 {
    host.access { cached in
        guard let engine = cached else { return fail(.state, "initialize Metal before folding") }
        let device = engine.queue.device
        guard let words, let output, wordCount > 0, wordCount.isMultiple(of: 2),
              UInt(bitPattern: words).isMultiple(of: 8),
              UInt(bitPattern: output).isMultiple(of: 8),
              bits == 32 || bits == 64,
              wordCount <= UInt(device.maxBufferLength / 8),
              var count = UInt32(exactly: wordCount / 2) else {
            return fail(.argument, "invalid word buffers, length or kernel width")
        }
        let bytes = Int(wordCount) * 8
        let pipeline = bits == 32 ? engine.narrow : engine.wide
        let width = min(128, pipeline.maxTotalThreadsPerThreadgroup)
        guard width > 0 else { return fail(.pipeline, "empty threadgroup") }
        let groups = (Int(count) + width - 1) / width
        guard groups * width <= Int(UInt32.max) else {
            return fail(.argument, "padded grid exceeds 32-bit thread indices")
        }
        guard let source = device.makeBuffer(length: bytes, options: .storageModeShared),
              let destination = device.makeBuffer(length: bytes, options: .storageModeShared) else {
            return fail(.allocation, "cannot allocate two \(bytes)-byte Metal buffers")
        }
        source.contents().copyMemory(from: UnsafeRawPointer(words), byteCount: bytes)
        guard let command = engine.queue.makeCommandBuffer(),
              let encoder = command.makeComputeCommandEncoder() else {
            return fail(.dispatch, "command buffer or compute encoder unavailable")
        }
        var challenge = SIMD2<UInt64>(r0, r1)
        encoder.setComputePipelineState(pipeline)
        encoder.setBuffer(source, offset: 0, index: 0)
        encoder.setBuffer(destination, offset: 0, index: 1)
        encoder.setBytes(&challenge, length: 16, index: 2)
        encoder.setBytes(&count, length: 4, index: 3)
        encoder.dispatchThreadgroups(MTLSize(width: groups, height: 1, depth: 1),
                                     threadsPerThreadgroup: MTLSize(width: width, height: 1, depth: 1))
        encoder.endEncoding()
        command.commit()
        command.waitUntilCompleted()
        guard command.status == .completed else {
            return fail(.dispatch, "Metal dispatch failed: \(String(describing: command.error))")
        }
        UnsafeMutableRawPointer(output).copyMemory(from: destination.contents(), byteCount: bytes)
        return .success
    }
}
