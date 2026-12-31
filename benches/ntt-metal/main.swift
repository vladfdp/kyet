// Standalone synchronous Metal additive transform experiment. Run from the
// workspace root using the commands in reports/additive-ntt/metal.md.
import Foundation
import Metal

struct Failure: Error, CustomStringConvertible {
    let description: String
    init(_ message: String) { description = message }
}

func note(_ message: String) {
    FileHandle.standardError.write(Data((message + "\n").utf8))
}

func now() -> UInt64 { DispatchTime.now().uptimeNanoseconds }

struct Stream {
    var seed: UInt64

    mutating func next() -> UInt64 {
        seed ^= seed << 13
        seed ^= seed >> 7
        seed ^= seed << 17
        return seed
    }
}

// This scalar oracle computes the product in 64 fixed shift-and-XOR steps.
func multiply(_ a: UInt64, _ b: UInt64) -> UInt64 {
    var x = a, y = b, p: UInt64 = 0
    for _ in 0..<64 {
        p ^= x & (0 &- (y & 1))
        x = (x << 1) ^ (0x1b & (0 &- (x >> 63)))
        y >>= 1
    }
    return p
}

func inverse(_ a: UInt64) -> UInt64 {
    precondition(a != 0)
    var power = UInt64.max - 1, factor = a, result: UInt64 = 1
    while power != 0 {
        if power & 1 == 1 { result = multiply(result, factor) }
        factor = multiply(factor, factor)
        power >>= 1
    }
    return result
}

// Row k has 2^k values, at offsets 2^k-1 through 2^(k+1)-2.
func twiddles(_ log: Int, shift: UInt64) -> [UInt64] {
    var basis = (0..<log).map { UInt64(1) << $0 }
    var table = [UInt64](repeating: 0, count: (1 << log) - 1)
    var origin = shift
    for i in 0..<log {
        let c = basis[i], normal = inverse(c)
        let start = (1 << (log - i - 1)) - 1
        table[start] = multiply(origin, normal)
        for j in i+1..<log {
            let b = basis[j], w = multiply(b, normal)
            let count = 1 << (j - i - 1)
            for k in 0..<count {
                table[start + count + k] = table[start + k] ^ w
            }
            basis[j] = multiply(b, b ^ c)
        }
        origin = multiply(origin, origin ^ c)
    }
    return table
}

// Recursively split left and right cosets independently of the GPU index code.
func reference(_ x: inout [UInt64], _ t: [UInt64], _ start: Int, _ n: Int, _ node: Int) {
    if n < 2 { return }
    let h = n / 2, w = t[node]
    for i in start..<start+h {
        let a = x[i] ^ multiply(w, x[i+h])
        x[i] = a
        x[i+h] ^= a
    }
    reference(&x, t, start, h, 2 * node + 1)
    reference(&x, t, start + h, h, 2 * node + 2)
}

struct Pass {
    let pipeline: MTLComputePipelineState
    let level: Int
    let groups: Int
    let workers: Int
    let scratch: Int
}

struct Schedule {
    let name: String
    let passes: [Pass]
}

struct Kernels {
    let name: String
    let stage: MTLComputePipelineState
    let radix4: MTLComputePipelineState
    let tile: MTLComputePipelineState
    let shuffle: MTLComputePipelineState
    let window: MTLComputePipelineState?

    init(_ device: MTLDevice, _ source: String, _ kind: Int) throws {
        let options = MTLCompileOptions()
        options.languageVersion = .version3_0
        options.preprocessorMacros = ["KIND": NSNumber(value: kind)]
        let lib = try device.makeLibrary(source: source, options: options)
        func compile(_ symbol: String) throws -> MTLComputePipelineState {
            guard let fn = lib.makeFunction(name: symbol) else { throw Failure("No shader " + symbol) }
            return try device.makeComputePipelineState(function: fn)
        }
        name = ["shift", "nibble", "kara"][kind]
        stage = try compile("stage")
        radix4 = try compile("radix4")
        tile = try compile("tile")
        shuffle = try compile("shuffle64")
        window = kind > 0 ? try compile("public_window") : nil
        note("\(name) SIMD width \(shuffle.threadExecutionWidth), max threads " +
             "\(stage.maxTotalThreadsPerThreadgroup)/\(radix4.maxTotalThreadsPerThreadgroup)/" +
             "\(tile.maxTotalThreadsPerThreadgroup)/\(shuffle.maxTotalThreadsPerThreadgroup)")
    }

    func schedules(_ log: Int, device: MTLDevice) -> [Schedule] {
        let n = 1 << log
        var schedules: [Schedule] = []
        for useFour in [false, true] {
            for tail in [0, 6, 8, 10, -6] {
                let levels = abs(tail)
                if levels > log || (useFour && log - levels < 2) { continue }
                var passes: [Pass] = []
                var left = log
                while left > levels {
                    let fused = useFour && left - levels >= 2
                    let pipeline = fused ? radix4 : stage
                    let threads = n / (fused ? 4 : 2)
                    var workers = min(256, threads)
                    while workers > pipeline.maxTotalThreadsPerThreadgroup { workers /= 2 }
                    passes.append(Pass(pipeline: pipeline, level: left - 1, groups: threads / workers,
                                       workers: workers, scratch: 0))
                    left -= fused ? 2 : 1
                }
                if levels > 0 {
                    let local = tail > 0
                    let pipeline = local ? tile : shuffle
                    if !local && pipeline.threadExecutionWidth != 32 { continue }
                    let workers = 1 << (levels - 1)
                    let scratch = local ? 16 * workers : 0
                    if workers > pipeline.maxTotalThreadsPerThreadgroup ||
                       scratch + pipeline.staticThreadgroupMemoryLength > device.maxThreadgroupMemoryLength {
                        continue
                    }
                    passes.append(Pass(pipeline: pipeline, level: levels - 1, groups: n >> levels,
                                       workers: workers, scratch: scratch))
                }
                let suffix = tail == 0 ? "global" : tail < 0 ? "shuffle" : "tile\(1 << levels)"
                let label = "\(name)-r\(useFour ? 4 : 2)-\(suffix)"
                schedules.append(Schedule(name: label, passes: passes))
                if !useFour, levels == 6, log > 6, let window = window,
                   window.threadExecutionWidth == 32, window.maxTotalThreadsPerThreadgroup >= 32 {
                    var specialized: [Pass] = []
                    var workers = 256
                    while workers > window.maxTotalThreadsPerThreadgroup || workers > n / 2 {
                        workers /= 2
                    }
                    for s in (6..<log).reversed() {
                        specialized.append(Pass(pipeline: window, level: s, groups: n / (2 * workers),
                                                workers: workers, scratch: 0))
                    }
                    specialized.append(passes.last!)
                    let k = name == "kara" ? 4 : 2
                    schedules.append(Schedule(name: "public-window\(k)-\(name)-\(suffix)", passes: specialized))
                }
            }
        }
        return schedules
    }
}

struct GPU {
    let device: MTLDevice
    let queue: MTLCommandQueue
    let kernels: [Kernels]

    init() throws {
        guard let device = MTLCreateSystemDefaultDevice(), let queue = device.makeCommandQueue()
        else { throw Failure("No Metal command queue available") }
        self.device = device
        self.queue = queue
        note("\(device.name), Apple7 \(device.supportsFamily(.apple7)), max buffer \(device.maxBufferLength), " +
             "max threadgroup memory \(device.maxThreadgroupMemoryLength)")
        let source = try String(contentsOfFile: "benches/ntt-metal/transform.metal", encoding: .utf8)
        let start = now()
        kernels = try (0...2).map { try Kernels(device, source, $0) }
        note("Runtime library and pipeline setup \(now()-start) ns")
    }

    func upload(_ words: [UInt64]) throws -> MTLBuffer {
        try words.withUnsafeBytes { bytes in
            guard bytes.count <= device.maxBufferLength,
                  let buffer = device.makeBuffer(bytes: bytes.baseAddress!, length: bytes.count,
                                                 options: .storageModeShared) else {
                throw Failure("Could not allocate \(bytes.count) shared bytes")
            }
            return buffer
        }
    }

    func execute(_ schedule: Schedule, x: MTLBuffer, t: MTLBuffer) throws -> UInt64 {
        guard let cmd = queue.makeCommandBuffer(),
              let enc = cmd.makeComputeCommandEncoder(dispatchType: .serial)
        else { throw Failure("Could not create Metal commands") }
        enc.setBuffer(x, offset: 0, index: 0)
        enc.setBuffer(t, offset: 0, index: 1)
        for pass in schedule.passes {
            enc.setComputePipelineState(pass.pipeline)
            var shape = SIMD2<UInt32>(UInt32(x.length / 8), UInt32(pass.level))
            enc.setBytes(&shape, length: MemoryLayout.size(ofValue: shape), index: 2)
            if pass.scratch > 0 { enc.setThreadgroupMemoryLength(pass.scratch, index: 0) }
            enc.dispatchThreadgroups(MTLSize(width: pass.groups, height: 1, depth: 1),
                                     threadsPerThreadgroup: MTLSize(width: pass.workers, height: 1, depth: 1))
        }
        enc.endEncoding()
        cmd.commit()
        cmd.waitUntilCompleted()
        guard cmd.status == .completed else {
            throw Failure("Metal failure in \(schedule.name) \(String(describing: cmd.error))")
        }
        guard cmd.gpuStartTime > 0 && cmd.gpuEndTime >= cmd.gpuStartTime else {
            throw Failure("Device timing unavailable")
        }
        return UInt64((cmd.gpuEndTime - cmd.gpuStartTime) * 1e9)
    }
}

struct Measurement {
    let wall: UInt64
    let gpu: UInt64?
}

struct Trial {
    let schedule: Schedule?
    let allocate: Bool

    var paired = false

    var name: String { schedule?.name ?? (paired ? "cpu-pair" : "cpu-pmull") }

    func run(_ gpu: GPU, input: [UInt64], table: [UInt64], expected: [UInt64],
             x: MTLBuffer, tw: MTLBuffer) throws -> Measurement {
        guard let schedule = schedule else {
            var output = input
            let initial = now()
            let elapsed = output.withUnsafeMutableBufferPointer { data in
                table.withUnsafeBufferPointer { factors in
                    let start = allocate ? initial : now()
                    if paired {
                        cpu_pair_ntt(data.baseAddress!, factors.baseAddress!, UInt32(data.count))
                    } else {
                        cpu_ntt(data.baseAddress!, factors.baseAddress!, UInt32(data.count))
                    }
                    return now() - start
                }
            }
            guard output == expected else { throw Failure("CPU mismatch") }
            return Measurement(wall: elapsed, gpu: nil)
        }
        if allocate {
            let start = now()
            let data = try gpu.upload(input)
            let factors = try gpu.upload(table)
            let interval = try gpu.execute(schedule, x: data, t: factors)
            let result = Array(UnsafeBufferPointer(start: data.contents().bindMemory(to: UInt64.self, capacity: input.count),
                                                   count: input.count))
            let elapsed = now() - start
            guard result == expected else { throw Failure("Fresh mismatch at \(name)") }
            return Measurement(wall: elapsed, gpu: interval)
        }
        input.withUnsafeBytes { x.contents().copyMemory(from: $0.baseAddress!, byteCount: $0.count) }
        let start = now()
        let interval = try gpu.execute(schedule, x: x, t: tw)
        let elapsed = now() - start
        let result = UnsafeBufferPointer(start: x.contents().bindMemory(to: UInt64.self, capacity: input.count),
                                        count: input.count)
        guard result.elementsEqual(expected) else { throw Failure("Resident mismatch at \(name)") }
        return Measurement(wall: elapsed, gpu: interval)
    }
}

func matrix(_ gpu: GPU, log: Int, rounds: Int, seed: UInt64, shift: UInt64) throws {
    let n = 1 << log
    var data = Stream(seed: 0x92b5_b9f0_326c_20eb)
    var order = Stream(seed: 0x760a_e1ce_a193_bb87 ^ seed)
    var input = (0..<n).map { _ in data.next() }
    // Include all singleton basis bits in the correctness-only fixtures.
    if rounds == 0 && n >= 128 {
        for j in 0..<64 { input[j] = UInt64(1) << j }
        input[64] = UInt64.max
        input[65] = 0
    }
    let table = twiddles(log, shift: shift)
    var expected = input
    reference(&expected, table, 0, n, 0)
    // Check the coefficient and point order by direct normalized-basis evaluation.
    if log == 2 {
        let scale = inverse(multiply(2, 3))
        for j in 0..<4 {
            let z = shift ^ UInt64(j)
            let w = multiply(multiply(z, z ^ 1), scale)
            let value = input[0] ^ multiply(input[1], z) ^
                multiply(input[2] ^ multiply(input[3], z), w)
            guard value == expected[j] else { throw Failure("Basis order mismatch") }
        }
    }
    let x = try gpu.upload(input), tw = try gpu.upload(table)
    let plans = gpu.kernels.flatMap { $0.schedules(log, device: gpu.device) }
    var cases = ([nil] + plans.map { Optional($0) }).flatMap { plan in
        [Trial(schedule: plan, allocate: false), Trial(schedule: plan, allocate: true)]
    }
    cases.append(Trial(schedule: nil, allocate: false, paired: true))
    cases.append(Trial(schedule: nil, allocate: true, paired: true))
    var samples = [[Measurement]](repeating: [], count: cases.count)
    var indices = Array(cases.indices)
    for round in 0...rounds {
        for i in indices.indices.dropFirst().reversed() { indices.swapAt(i, Int(order.next() % UInt64(i + 1))) }
        for i in indices {
            let sample = try autoreleasepool {
                try cases[i].run(gpu, input: input, table: table, expected: expected, x: x, tw: tw)
            }
            if round > 0 { samples[i].append(sample) }
        }
    }
    note("Verified \(cases.count) cases at 2^\(log), \(rounds) timed rounds")
    if rounds > 0 {
        for (trial, observations) in zip(cases, samples) {
            let wall = observations.map { String($0.wall) }.joined(separator: "\t")
            let device = observations.map { $0.gpu.map(String.init) ?? "-" }.joined(separator: "\t")
            let mode = trial.allocate ? "fresh" : "resident"
            print("\(log)\t\(trial.name)\t\(mode)\t\(trial.schedule?.passes.count ?? 0)\t\(wall)\t\(device)")
        }
    }
}

do {
    let gpu = try GPU()
    let args = Array(CommandLine.arguments.dropFirst())
    if args.isEmpty {
        for log in 1...11 {
            for shift: UInt64 in [0, 0xc243_a68a_971f_e80e] {
                try matrix(gpu, log: log, rounds: 0, seed: 1, shift: shift)
            }
        }
    } else {
        guard args.count >= 3, let rounds = Int(args[0]), (1...101).contains(rounds),
              let seed = UInt64(args[1]) else { throw Failure("Expected ROUNDS SEED LOG_N...") }
        let columns = ["wall", "gpu"].flatMap { name in (1...rounds).map { "\(name)_ns_\($0)" } }
        print("log_n\tkernel\tmode\tdispatches\t" + columns.joined(separator: "\t"))
        for arg in args.dropFirst(2) {
            guard let log = Int(arg), (1...20).contains(log) else { throw Failure("Expected 1...20") }
            try matrix(gpu, log: log, rounds: rounds, seed: seed, shift: 0xc243_a68a_971f_e80e)
        }
    }
} catch {
    note("\(error)")
    exit(1)
}
