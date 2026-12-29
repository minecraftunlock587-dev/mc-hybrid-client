use bytemuck::{Pod, Zeroable};

/// Fixed 64-byte off-heap shared memory layout between Java/Kotlin (DirectByteBuffer)
/// and Rust. Avoids per-event JNI calls and GC allocations on mobile.
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, Pod, Zeroable)]
pub struct SharedInputState {
    /// Forward (+1.0) / Backward (-1.0) movement axis
    pub move_forward: f32,
    /// Strafe Right (+1.0) / Left (-1.0) movement axis
    pub move_right: f32,
    /// Ascend (+1.0) / Descend (-1.0) vertical axis
    pub move_up: f32,
    /// Accumulated horizontal camera rotation delta (radians), reset by Rust each frame
    pub delta_yaw: f32,
    /// Accumulated vertical camera rotation delta (radians), reset by Rust each frame
    pub delta_pitch: f32,
    /// Bitflags reserved for actions (bit 0 = jump, bit 1 = sneak, bit 2 = break, bit 3 = place)
    pub action_flags: u32,
    /// Frame counter written by Rust so Java/Fabric can observe engine ticks
    pub engine_frame_count: u64,
    /// Reserved 32 bytes for Phase 2-4 batched world/Fabric metadata
    pub reserved: [u32; 8],
}

pub const SHARED_BUFFER_BYTES: usize = std::mem::size_of::<SharedInputState>();

/// Non-owning view into a pinned Java DirectByteBuffer.
/// Safety invariant: NativeBridge.kt retains a strong reference to the ByteBuffer
/// for the entire lifetime of the native EngineState handle.
pub struct SharedBufferView {
    ptr: *mut SharedInputState,
}

impl SharedBufferView {
    /// # Safety
    /// `raw_ptr` must point to a valid, properly aligned DirectByteBuffer of at least
    /// `SHARED_BUFFER_BYTES` bytes that remains live until `EngineState` is destroyed.
    pub unsafe fn from_raw(raw_ptr: *mut u8, capacity: usize) -> Option<Self> {
        if raw_ptr.is_null() || capacity < SHARED_BUFFER_BYTES {
            return None;
        }
        if (raw_ptr as usize) % std::mem::align_of::<SharedInputState>() != 0 {
            return None;
        }
        Some(Self {
            ptr: raw_ptr as *mut SharedInputState,
        })
    }

    /// Reads the current input state and consumes accumulated touch look deltas.
    pub fn consume_input(&mut self) -> SharedInputState {
        unsafe {
            let state = std::ptr::read_volatile(self.ptr);
            // Reset one-shot look deltas after consuming them
            let mut cleared = state;
            cleared.delta_yaw = 0.0;
            cleared.delta_pitch = 0.0;
            cleared.engine_frame_count = state.engine_frame_count.wrapping_add(1);
            std::ptr::write_volatile(self.ptr, cleared);
            state
        }
    }
}
