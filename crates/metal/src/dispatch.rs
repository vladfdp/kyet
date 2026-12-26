use crate::Error;
use objc2::{
    rc::{Retained, autoreleasepool},
    runtime::ProtocolObject,
};
use objc2_foundation::NSString;
use objc2_metal::*;
use std::{collections::HashMap, ptr::NonNull, slice};

// Required for MTLCreateSystemDefaultDevice in a command-line process.
#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {}

type Handle<T> = Retained<ProtocolObject<T>>;
const SOURCE: &str = concat!(
    "#include <metal_stdlib>\nusing namespace metal;\n",
    include_str!("../shaders/reference.metal"),
    include_str!("../shaders/karatsuba.metal"),
    include_str!("../shaders/probes.metal"),
    include_str!("../shaders/window.metal"),
    include_str!("../shaders/fold.metal"),
    include_str!("../shaders/consuming.metal"),
    include_str!("../shaders/evaluate.metal"),
    include_str!("../shaders/early.metal"),
    include_str!("../shaders/tail.metal"),
    include_str!("../shaders/conversions.metal"),
    include_str!("../shaders/equality.metal"),
    include_str!("../shaders/micro.metal"),
    include_str!("../shaders/factor.metal"),
    include_str!("../shaders/tiles.metal"),
    include_str!("../shaders/product_round.metal"),
    include_str!("../shaders/additive.metal"),
    include_str!("../shaders/scan.metal"),
    include_str!("../shaders/packed.metal"),
    include_str!("../shaders/sliced.metal"),
    include_str!("../shaders/scales.metal"),
    include_str!("../shaders/bitdot.metal"),
    include_str!("../shaders/blocked.metal"),
    include_str!("../shaders/dot.metal"),
    include_str!("../shaders/probe.metal")
);

/// A device, serial queue and lazily built compute pipelines.
///
/// Operations wait for completion. Create one context and reuse it across calls.
pub struct MetalContext {
    pub(crate) basis: Option<(crate::Direction, bool, Buffer)>,
    pub(crate) identity: std::rc::Rc<()>,
    pub(crate) pool: Vec<Buffer>,
    device: Handle<dyn MTLDevice>,
    queue: Handle<dyn MTLCommandQueue>,
    library: Handle<dyn MTLLibrary>,
    pipelines: HashMap<&'static str, Handle<dyn MTLComputePipelineState>>,
    interval: Option<f64>,
}

// A buffer has one Rust owner. No mapping may escape a synchronous operation.
pub(crate) struct Buffer {
    raw: Handle<dyn MTLBuffer>,
    pub(crate) private: bool,
}

impl Buffer {
    pub fn bytes(&self) -> usize {
        self.raw.length()
    }
    pub fn words(&self) -> &[u64] {
        assert!(!self.private);
        assert!(self.raw.contents().cast::<u64>().as_ptr().is_aligned());
        // SAFETY: shared Metal buffers are zero initialized, aligned and sized in
        // whole words. CPU access is confined to before submit or after the wait.
        unsafe { slice::from_raw_parts(self.raw.contents().cast().as_ptr(), self.bytes() / 8) }
    }
    pub fn words_mut(&mut self) -> &mut [u64] {
        assert!(!self.private);
        assert!(self.raw.contents().cast::<u64>().as_ptr().is_aligned());
        // SAFETY: as above, with exclusive ownership for the entire CPU write.
        unsafe { slice::from_raw_parts_mut(self.raw.contents().cast().as_ptr(), self.bytes() / 8) }
    }
}

// Private ABI. Callers must bound the grid by the kernel's actual read/write
// footprint and supply every parameter. Only built-in shaders are callable.
pub(crate) struct Job<'a> {
    pub name: &'static str,
    pub buffers: [Option<&'a Buffer>; 3],
    pub params: &'a [u64],
    pub threads: usize,
    pub group: usize,
}

fn size(width: usize) -> MTLSize {
    MTLSize {
        width,
        height: 1,
        depth: 1,
    }
}

impl MetalContext {
    /// Opens the system GPU and compiles the embedded MSL 3.0 source.
    pub fn new() -> Result<Self, Error> {
        autoreleasepool(|_| {
            let device = MTLCreateSystemDefaultDevice().ok_or(Error::Device)?;
            if !device.supportsFamily(MTLGPUFamily::Apple7) {
                return Err(Error::Device);
            }
            let queue = device.newCommandQueue().ok_or(Error::Device)?;
            let options = MTLCompileOptions::new();
            options.setLanguageVersion(MTLLanguageVersion::Version3_0);
            let library = device
                .newLibraryWithSource_options_error(&NSString::from_str(SOURCE), Some(&options))
                .map_err(|e| Error::Compile(e.to_string()))?;
            Ok(Self {
                basis: None,
                identity: std::rc::Rc::new(()),
                pool: Vec::new(),
                device,
                queue,
                library,
                pipelines: HashMap::new(),
                interval: None,
            })
        })
    }

    /// Returns the device name, maximum buffer bytes and recommended working-set bytes.
    pub fn device_info(&self) -> (String, usize, u64) {
        (
            self.device.name().to_string(),
            self.device.maxBufferLength(),
            self.device.recommendedMaxWorkingSetSize(),
        )
    }

    /// Returns the most recently submitted command's GPU interval in seconds when available.
    pub fn gpu_seconds(&self) -> Option<f64> {
        self.interval
    }

    pub(crate) fn alloc(&self, bytes: usize, private: bool) -> Result<Buffer, Error> {
        if bytes == 0
            || bytes % 8 != 0
            || bytes > self.device.maxBufferLength()
            || bytes > isize::MAX as usize
        {
            return Err(Error::Limit);
        }
        let mode = if private {
            MTLResourceOptions::StorageModePrivate
        } else {
            MTLResourceOptions::StorageModeShared
        };
        let raw = self
            .device
            .newBufferWithLength_options(bytes, mode)
            .ok_or(Error::Allocation)?;
        Ok(Buffer { raw, private })
    }

    fn pipeline(
        &mut self,
        name: &'static str,
    ) -> Result<&ProtocolObject<dyn MTLComputePipelineState>, Error> {
        if let std::collections::hash_map::Entry::Vacant(slot) = self.pipelines.entry(name) {
            let function = self
                .library
                .newFunctionWithName(&NSString::from_str(name))
                .ok_or_else(|| Error::Compile(name.into()))?;
            let pipeline = self
                .device
                .newComputePipelineStateWithFunction_error(&function)
                .map_err(|e| Error::Compile(e.to_string()))?;
            slot.insert(pipeline);
        }
        Ok(&self.pipelines[name])
    }

    pub(crate) fn submit(&mut self, jobs: &[Job<'_>]) -> Result<(), Error> {
        self.interval = None;
        autoreleasepool(|_| {
            let command = self
                .queue
                .commandBuffer()
                .ok_or_else(|| Error::Execution("command buffer".into()))?;
            for j in jobs {
                let pipeline = self.pipeline(j.name)?;
                let width = if j.group == 0 {
                    pipeline.threadExecutionWidth()
                } else {
                    j.group
                };
                if width == 0
                    || width > pipeline.maxTotalThreadsPerThreadgroup()
                    || j.threads == 0
                    || j.threads > u32::MAX as usize
                    || j.params.len() >= 512
                {
                    return Err(Error::Limit);
                }
                // One encoder per pass. Default hazard tracking orders dependent
                // accesses to these directly bound resources on the serial queue.
                let encoder = command
                    .computeCommandEncoder()
                    .ok_or_else(|| Error::Execution("compute encoder".into()))?;
                encoder.setComputePipelineState(pipeline);
                for (slot, buffer) in [0, 1, 3].into_iter().zip(j.buffers) {
                    if let Some(b) = buffer {
                        // SAFETY: bindings start at zero, jobs borrow live Metal
                        // allocations through completion, and CPU mappings are idle.
                        unsafe { encoder.setBuffer_offset_atIndex(Some(&b.raw), 0, slot) };
                    }
                }
                if !j.params.is_empty() {
                    // SAFETY: Metal copies less than 4 KiB of initialized words here.
                    unsafe {
                        encoder.setBytes_length_atIndex(
                            NonNull::from(j.params).cast(),
                            std::mem::size_of_val(j.params),
                            2,
                        )
                    };
                }
                encoder.dispatchThreads_threadsPerThreadgroup(size(j.threads), size(width));
                encoder.endEncoding();
            }
            command.commit();
            command.waitUntilCompleted();
            completed(command.status(), || format!("{:?}", command.error()))?;
            let (start, end) = (command.GPUStartTime(), command.GPUEndTime());
            self.interval = (start > 0.0 && end >= start).then_some(end - start);
            Ok(())
        })
    }

    /// Checks dispatch and shared readback, returning SIMD width and maximum threads per group.
    pub fn probe(&mut self) -> Result<(usize, usize), Error> {
        let pipeline = self.pipeline("probe")?;
        let limits = (
            pipeline.threadExecutionWidth(),
            pipeline.maxTotalThreadsPerThreadgroup(),
        );
        let mut data = self.alloc(16, false)?;
        data.words_mut().copy_from_slice(&[0, 1 << 63]);
        self.submit(&[Job {
            name: "probe",
            buffers: [Some(&data), None, None],
            params: &[],
            threads: 2,
            group: 0,
        }])?;
        if data.words() != [1, (1 << 63) ^ 1] {
            return Err(Error::Execution("probe mismatch".into()));
        }
        Ok(limits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires an Apple GPU"]
    fn device() {
        let mut gpu = MetalContext::new().unwrap();
        println!(
            "device {:?}, pipeline {:?}",
            gpu.device_info(),
            gpu.probe().unwrap()
        );
        assert!(matches!(gpu.alloc(usize::MAX, false), Err(Error::Limit)));
        assert!(matches!(gpu.pipeline("missing"), Err(Error::Compile(_))));
        assert!(matches!(
            gpu.submit(&[Job {
                name: "probe",
                buffers: [None; 3],
                params: &[],
                threads: 0,
                group: 0
            }]),
            Err(Error::Limit)
        ));
    }
}
impl MetalContext {
    pub(crate) fn geometry(&mut self, name: &'static str) -> Result<(usize, usize), Error> {
        let p = self.pipeline(name)?;
        Ok((p.threadExecutionWidth(), p.maxTotalThreadsPerThreadgroup()))
    }
}

// A terminal error is not permission to read a partially written result.
fn completed(status: MTLCommandBufferStatus, detail: impl FnOnce() -> String) -> Result<(), Error> {
    if status == MTLCommandBufferStatus::Completed {
        Ok(())
    } else {
        Err(Error::Execution(detail()))
    }
}

#[test]
fn rejects_partial_and_failed_commands_before_readback() {
    for status in [
        MTLCommandBufferStatus::Scheduled,
        MTLCommandBufferStatus::Error,
    ] {
        assert_eq!(
            completed(status, || "failed command".into()),
            Err(Error::Execution("failed command".into()))
        );
    }
    assert_eq!(
        completed(MTLCommandBufferStatus::Completed, || unreachable!()),
        Ok(())
    );
}
