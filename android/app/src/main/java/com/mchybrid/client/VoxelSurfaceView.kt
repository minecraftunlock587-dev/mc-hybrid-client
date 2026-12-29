package com.mchybrid.client

import android.content.Context
import android.view.Choreographer
import android.view.SurfaceHolder
import android.view.SurfaceView

/**
 * Hands Android's ANativeWindow directly to Rust wgpu (Vulkan) and drives frames
 * via Choreographer VSync callbacks with zero per-frame heap allocations.
 */
class VoxelSurfaceView(context: Context) : SurfaceView(context),
    SurfaceHolder.Callback,
    Choreographer.FrameCallback {

    private var nativeHandle: Long = 0L
    private var isResumed: Boolean = false
    private var isLoopRunning: Boolean = false

    init {
        holder.addCallback(this)
        isFocusable = true
        isFocusableInTouchMode = true
    }

    fun onHostResume() {
        isResumed = true
        startLoopIfReady()
    }

    fun onHostPause() {
        isResumed = false
        stopLoop()
    }

    override fun surfaceCreated(holder: SurfaceHolder) {
        // Engine initialization occurs in surfaceChanged once exact pixel dimensions are known.
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        if (width <= 0 || height <= 0) return

        if (nativeHandle == 0L) {
            nativeHandle = NativeBridge.nativeCreate(
                holder.surface,
                width,
                height,
                NativeBridge.sharedInputBuffer
            )
        } else {
            NativeBridge.nativeResize(nativeHandle, width, height)
        }
        startLoopIfReady()
    }

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        stopLoop()
        if (nativeHandle != 0L) {
            NativeBridge.nativeDestroy(nativeHandle)
            nativeHandle = 0L
        }
    }

    override fun doFrame(frameTimeNanos: Long) {
        if (!isLoopRunning || nativeHandle == 0L) return
        NativeBridge.nativeRenderFrame(nativeHandle)
        Choreographer.getInstance().postFrameCallback(this)
    }

    private fun startLoopIfReady() {
        if (isResumed && nativeHandle != 0L && !isLoopRunning) {
            isLoopRunning = true
            Choreographer.getInstance().postFrameCallback(this)
        }
    }

    private fun stopLoop() {
        if (isLoopRunning) {
            isLoopRunning = false
            Choreographer.getInstance().removeFrameCallback(this)
        }
    }
    }
