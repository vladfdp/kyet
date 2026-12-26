// Isolated macOS benchmark. The fixture contains public deterministic inputs.
import Foundation
import Metal

struct Failure: Error, CustomStringConvertible {
    let description: String
    init(_ text: String) { description = text }
}

func now() -> UInt64 { DispatchTime.now().uptimeNanoseconds }

// Check every Rust fixture independently, even without a Metal device.
func verifyHost(_ fixture: UnsafeRawPointer, _ bytes: Int) throws {
    func word(_ i: Int) -> UInt64 {
        UInt64(littleEndian: fixture.loadUnaligned(fromByteOffset: i * 8, as: UInt64.self))
    }
    let count = bytes / 16
    for i in 0..<count {
        let a = word(2 + 2 * i)
        let b = word(3 + 2 * i)
        for coordinate in 0..<2 {
            var r = word(coordinate)
            var delta = a ^ b
            var value = coordinate == 0 ? a : 0
            while delta != 0 {
                if delta & 1 != 0 { value ^= r }
                r = (r << 1) ^ (r >> 63 == 0 ? 0 : 0x1b)
                delta >>= 1
            }
            guard value == word(2 + count * 2 + i * 2 + coordinate) else {
                throw Failure("host mismatch at output \(i), coordinate \(coordinate)")
            }
        }
    }
    print("#host_verified\t\(count)")
}

struct Buffers {
    let input: MTLBuffer
    let output: MTLBuffer

    init(_ device: MTLDevice, _ bytes: Int) throws {
        guard let source = device.makeBuffer(length: bytes, options: .storageModeShared),
              let destination = device.makeBuffer(length: bytes, options: .storageModeShared) else {
            throw Failure("cannot allocate \(bytes)-byte Metal buffers")
        }
        input = source
        output = destination
    }
}

struct Bench {
    let queue: MTLCommandQueue
    let pipeline: MTLComputePipelineState
    let width: Int
    let fixture: UnsafeRawPointer
    let bytes: Int

    // The full path ends with an owned host copy. The resident path ends at
    // synchronization. Both compare all output bytes after stopping the clock.
    func iteration(_ resident: Buffers?, _ label: String, _ index: Int) throws {
        let start = now()
        let buffers = try resident ?? Buffers(queue.device, bytes)
        let allocated = now()
        if resident == nil {
            buffers.input.contents().copyMemory(from: fixture + 16, byteCount: bytes)
        }
        let packed = now()
        guard let cmd = queue.makeCommandBuffer(),
              let encoder = cmd.makeComputeCommandEncoder() else {
            throw Failure("cannot create command buffer or encoder")
        }
        var count = UInt32(bytes / 16)
        encoder.setComputePipelineState(pipeline)
        encoder.setBuffer(buffers.input, offset: 0, index: 0)
        encoder.setBuffer(buffers.output, offset: 0, index: 1)
        encoder.setBytes(fixture, length: 16, index: 2)
        encoder.setBytes(&count, length: 4, index: 3)
        let groups = (Int(count) + width - 1) / width
        encoder.dispatchThreadgroups(MTLSize(width: groups, height: 1, depth: 1),
                                     threadsPerThreadgroup: MTLSize(width: width, height: 1, depth: 1))
        encoder.endEncoding()
        cmd.commit()
        let submitted = now()
        cmd.waitUntilCompleted()
        let completed = now()
        guard cmd.status == .completed else {
            throw Failure("Metal dispatch failed: \(String(describing: cmd.error))")
        }

        let expected = fixture + 16 + bytes
        let end: UInt64
        let ok: Bool
        if resident == nil {
            let copy = Data(bytes: buffers.output.contents(), count: bytes)
            end = now()
            ok = copy.withUnsafeBytes { (data: UnsafeRawBufferPointer) in
                memcmp(data.baseAddress!, expected, bytes) == 0
            }
        } else {
            end = completed
            ok = memcmp(buffers.output.contents(), expected, bytes) == 0
        }
        guard ok else { throw Failure("\(label) mismatch at sample \(index)") }
        if index >= 0 {
            let gpu = cmd.gpuEndTime - cmd.gpuStartTime
            let gpuNs = gpu > 0 ? String(UInt64((gpu * 1e9).rounded())) : ""
            let fields = [label, String(index), String(end - start),
                          resident == nil ? String(allocated - start) : "",
                          resident == nil ? String(packed - allocated) : "",
                          String(submitted - packed), String(completed - submitted),
                          resident == nil ? String(end - completed) : "", gpuNs]
            print(fields.joined(separator: "\t"))
        }
    }

    func run(_ label: String, _ reuse: Bool, _ samples: Int, _ warmup: Int) throws {
        let existing = reuse ? try Buffers(queue.device, bytes) : nil
        existing?.input.contents().copyMemory(from: fixture + 16, byteCount: bytes)
        for index in -warmup..<samples {
            try autoreleasepool { try iteration(existing, label, index) }
        }
        print("#verified_\(label)\t\(bytes / 16)")
    }
}

func run() throws {
    let args = CommandLine.arguments
    guard args.count == 6, let samples = Int(args[3]), let warmup = Int(args[4]),
          samples >= 0, warmup > 0 else {
        throw Failure("usage: fold-metal FIXTURE MSL SAMPLES WARMUP forward|reverse")
    }
    let reverse = args[5] == "reverse"
    let data = try Data(contentsOf: URL(fileURLWithPath: args[1]))
    guard data.count >= 48, (data.count - 16) % 32 == 0 else {
        throw Failure("invalid fixture length")
    }
    let bytes = (data.count - 16) / 2
    let shader = try String(contentsOfFile: args[2], encoding: .utf8)
    try data.withUnsafeBytes { (raw: UnsafeRawBufferPointer) in
        let fixture = raw.baseAddress!
        if samples == 0 { try verifyHost(fixture, bytes) }
        let setup = now()
        guard let device = MTLCreateSystemDefaultDevice() else {
            print("#unavailable\tno Metal device")
            return
        }
        guard let queue = device.makeCommandQueue() else {
            throw Failure("cannot create command queue")
        }
        print("#device_queue_ns\t\(now() - setup)")
        print("#device\t\(device.name)")
        print("#unified_memory\t\(device.hasUnifiedMemory)")
        for wide in (reverse ? [true, false] : [false, true]) {
            let name = wide ? "u64" : "u32"
            let compilation = now()
            let pipeline: MTLComputePipelineState
            do {
                let source = (wide ? "#define USE_ULONG 1\n" : "") + shader
                let library = try device.makeLibrary(source: source, options: nil)
                guard let function = library.makeFunction(name: "fold") else {
                    throw Failure("missing fold function")
                }
                pipeline = try device.makeComputePipelineState(function: function)
            } catch {
                if !wide { throw error }
                let reason = String(describing: error).split(whereSeparator: { $0.isNewline }).first
                print("#unsupported_u64\t\(reason ?? "pipeline unavailable")")
                continue
            }
            print("#pipeline_\(name)_ns\t\(now() - compilation)")
            let width = min(128, pipeline.maxTotalThreadsPerThreadgroup)
            print("#width_\(name)\t\(width)")
            let bench = Bench(queue: queue, pipeline: pipeline, width: width,
                              fixture: fixture, bytes: bytes)
            for reuse in (reverse ? [true, false] : [false, true]) {
                let mode = name + (reuse ? "_resident" : "_full")
                try autoreleasepool { try bench.run(mode, reuse, samples, warmup) }
            }
        }
    }
}

do {
    try run()
} catch {
    FileHandle.standardError.write(Data("fold-metal: \(error)\n".utf8))
    exit(1)
}
