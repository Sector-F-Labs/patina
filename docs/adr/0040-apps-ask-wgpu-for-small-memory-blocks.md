# 0040. Apps ask wgpu for small memory blocks: `frame::wgpu`

Date: 2026-12-17

## Status

Accepted

## Context

A Patina desktop on an NVIDIA card hung: the driver logged "NVRM: dmaAllocMapping_GM107: can't
alloc VA space for mapping" for an hour, then the GPU stopped answering (Xid 175, then 154, "GPU
Reset Required") and only a reboot brought it back. That's an open NVIDIA bug (5762513) which
NVIDIA reproduced and found gone with Resizable BAR on. Without Resizable BAR the CPU-visible
window onto the card's memory, BAR1, is 256 MiB for the whole machine.

Measured with `nvidia-smi -q -d MEMORY`: one Files window took 70 MiB of BAR1, and gave it back
when it closed. eframe renders through wgpu on Vulkan, and wgpu's default memory hint,
`Performance`, makes gpu-allocator take CPU-writable memory in blocks of at least 64 MiB; on
NVIDIA that memory type is device-local and host-visible, which is BAR1. Four Patina windows
filled it. An egui window's buffers (vertices, indices, uniforms) are a few megabytes at most.

Turning Resizable BAR on fixes the machine it's done on, but not every board or card has it.

## Decision

- `patina::frame::wgpu()` gives eframe's `wgpu_options` with the device asking for
  `MemoryHints::MemoryUsage`: blocks of 4 to 32 MiB for CPU-writable memory, 8 to 64 MiB for the
  rest.
- Every Patina app passes it in its `NativeOptions` (`wgpu_options: patina::frame::wgpu()`); the
  skill's template does.

## Consequences

- A Files window takes 10 MiB of BAR1 instead of 70, so many windows fit in 256 MiB.
- More, smaller allocations: wgpu calls the driver a little more often as an app's memory grows.
  For a window of widgets that isn't measurable; an app drawing large scenes could pass its own
  configuration.
- It's one more line in each app's options; an app that leaves it out still works, with wgpu's
  default.
