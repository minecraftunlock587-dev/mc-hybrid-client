package com.mchybrid.client

import android.view.Surface
import java.nio.ByteBuffer
import java.nio.ByteOrder

/**
 * JNI bridge + 64-byte off-heap DirectByteBuffer matching rust-core/src/bridge.rs.
 * Keeps a strong reference to [sharedInputBuffer] for the entire engine lifetime.
 */
object NativeBridge {

    private const val SHARED_BUFFER_SIZE = 64

    // Exact byte offsets matching #[repr(C)] SharedInputState in bridge.rs
    private const val OFF_MOVE_FORWARD = 0
    private const val OFF_MOVE_RIGHT = 4
    private const val OFF_MOVE_UP = 8
    private const val OFF_DELTA_YAW = 12
    private const val OFF_DELTA_PITCH = 16
    private const val OFF_ACTION_FLAGS = 20
    private const val OFF_FRAME_COUNT = 24

    init {
        System.loadLibrary("mc_core")
    }

    val sharedInputBuffer: ByteBuffer = ByteBuffer
        .allocateDirect(SHARED_BUFFER_SIZE)
        .order(ByteOrder.nativeOrder())

    fun setMoveAxes(forward: Float, right: Float) {
        sharedInputBuffer.putFloat(OFF_MOVE_FORWARD, forward)
        sharedInputBuffer.putFloat(OFF_MOVE_RIGHT, right)
    }

    fun setVerticalAxis(up: Float) {
        sharedInputBuffer.putFloat(OFF_MOVE_UP, up)
    }

    fun addLookDelta(deltaYawRad: Float, deltaPitchRad: Float) {
        val currentYaw = sharedInputBuffer.getFloat(OFF_DELTA_YAW)
        val currentPitch = sharedInputBuffer.getFloat(OFF_DELTA_PITCH)
        sharedInputBuffer.putFloat(OFF_DELTA_YAW, currentYaw + deltaYawRad)
        sharedInputBuffer.putFloat(OFF_DELTA_PITCH, currentPitch + deltaPitchRad)
    }

    fun setActionFlags(flags: Int) {
        sharedInputBuffer.putInt(OFF_ACTION_FLAGS, flags)
    }

    fun readEngineFrameCount(): Long {
        return sharedInputBuffer.getLong(OFF_FRAME_COUNT)
    }

    @JvmStatic
    external fun nativeCreate(
        surface: Surface,
        width: Int,
        height: Int,
        sharedBuffer: ByteBuffer
    ): Long

    @JvmStatic
    external fun nativeResize(handle: Long, width: Int, height: Int)

    @JvmStatic
    external fun nativeRenderFrame(handle: Long)

    @JvmStatic
    external fun nativeDestroy(handle: Long)
}
