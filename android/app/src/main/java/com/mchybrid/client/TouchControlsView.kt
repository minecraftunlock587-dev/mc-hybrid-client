package com.mchybrid.client

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.view.MotionEvent
import android.view.View
import kotlin.math.hypot

/**
 * Multi-touch mobile overlay:
 * - Left half: virtual thumbstick (move forward/back/strafe)
 * - Right-bottom buttons: UP / DOWN flight controls
 * - Right half drag: smooth camera yaw/pitch rotation
 */
class TouchControlsView(context: Context) : View(context) {

    private var movePointerId = MotionEvent.INVALID_POINTER_ID
    private var lookPointerId = MotionEvent.INVALID_POINTER_ID
    private var upPointerId = MotionEvent.INVALID_POINTER_ID
    private var downPointerId = MotionEvent.INVALID_POINTER_ID

    private var stickCenterX = 0f
    private var stickCenterY = 0f
    private var stickKnobX = 0f
    private var stickKnobY = 0f

    private var lastLookX = 0f
    private var lastLookY = 0f

    private val density = resources.displayMetrics.density
    private val stickRadius = 56f * density
    private val knobRadius = 22f * density
    private val btnRadius = 28f * density
    private val lookSensitivity = 0.0045f

    private val ringPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.argb(90, 255, 255, 255)
        style = Paint.Style.STROKE
        strokeWidth = 3f * density
    }

    private val fillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.argb(80, 255, 255, 255)
        style = Paint.Style.FILL
    }

    private val activeFillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.argb(150, 140, 220, 255)
        style = Paint.Style.FILL
    }

    private val textPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.WHITE
        textSize = 13f * density
        textAlign = Paint.Align.CENTER
    }

    private fun upBtnCenterX(): Float = width - 52f * density
    private fun upBtnCenterY(): Float = height - 122f * density
    private fun downBtnCenterX(): Float = width - 52f * density
    private fun downBtnCenterY(): Float = height - 52f * density

    override fun onDraw(canvas: Canvas) {
        // Draw active virtual thumbstick
        if (movePointerId != MotionEvent.INVALID_POINTER_ID) {
            canvas.drawCircle(stickCenterX, stickCenterY, stickRadius, ringPaint)
            canvas.drawCircle(stickKnobX, stickKnobY, knobRadius, fillPaint)
        } else {
            val restX = 92f * density
            val restY = height - 92f * density
            canvas.drawCircle(restX, restY, stickRadius * 0.85f, ringPaint)
            canvas.drawCircle(restX, restY, knobRadius * 0.85f, fillPaint)
        }

        // Draw UP / DOWN vertical movement buttons
        val upPaint = if (upPointerId != MotionEvent.INVALID_POINTER_ID) activeFillPaint else fillPaint
        val downPaint = if (downPointerId != MotionEvent.INVALID_POINTER_ID) activeFillPaint else fillPaint

        canvas.drawCircle(upBtnCenterX(), upBtnCenterY(), btnRadius, upPaint)
        canvas.drawCircle(upBtnCenterX(), upBtnCenterY(), btnRadius, ringPaint)
        canvas.drawText("UP", upBtnCenterX(), upBtnCenterY() + 5f * density, textPaint)

        canvas.drawCircle(downBtnCenterX(), downBtnCenterY(), btnRadius, downPaint)
        canvas.drawCircle(downBtnCenterX(), downBtnCenterY(), btnRadius, ringPaint)
        canvas.drawText("DN", downBtnCenterX(), downBtnCenterY() + 5f * density, textPaint)
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        val actionIndex = event.actionIndex
        val pointerId = event.getPointerId(actionIndex)

        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                val x = event.getX(actionIndex)
                val y = event.getY(actionIndex)

                if (isInsideCircle(x, y, upBtnCenterX(), upBtnCenterY(), btnRadius * 1.25f)) {
                    upPointerId = pointerId
                    updateVerticalAxis()
                } else if (isInsideCircle(x, y, downBtnCenterX(), downBtnCenterY(), btnRadius * 1.25f)) {
                    downPointerId = pointerId
                    updateVerticalAxis()
                } else if (x < width * 0.45f && movePointerId == MotionEvent.INVALID_POINTER_ID) {
                    movePointerId = pointerId
                    stickCenterX = x
                    stickCenterY = y
                    stickKnobX = x
                    stickKnobY = y
                    NativeBridge.setMoveAxes(0f, 0f)
                } else if (lookPointerId == MotionEvent.INVALID_POINTER_ID) {
                    lookPointerId = pointerId
                    lastLookX = x
                    lastLookY = y
                }
                invalidate()
            }

            MotionEvent.ACTION_MOVE -> {
                for (i in 0 until event.pointerCount) {
                    val id = event.getPointerId(i)
                    val x = event.getX(i)
                    val y = event.getY(i)

                    if (id == movePointerId) {
                        val dx = x - stickCenterX
                        val dy = y - stickCenterY
                        val dist = hypot(dx, dy)
                        val clamped = dist.coerceAtMost(stickRadius)
                        val scale = if (dist > 0.001f) clamped / dist else 0f

                        stickKnobX = stickCenterX + dx * scale
                        stickKnobY = stickCenterY + dy * scale

                        val rightAxis = (stickKnobX - stickCenterX) / stickRadius
                        val forwardAxis = -(stickKnobY - stickCenterY) / stickRadius
                        NativeBridge.setMoveAxes(forwardAxis, rightAxis)
                        invalidate()
                    } else if (id == lookPointerId) {
                        val dx = x - lastLookX
                        val dy = y - lastLookY
                        lastLookX = x
                        lastLookY = y
                        NativeBridge.addLookDelta(dx * lookSensitivity, -dy * lookSensitivity)
                    }
                }
            }

            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP, MotionEvent.ACTION_CANCEL -> {
                if (event.actionMasked == MotionEvent.ACTION_CANCEL) {
                    movePointerId = MotionEvent.INVALID_POINTER_ID
                    lookPointerId = MotionEvent.INVALID_POINTER_ID
                    upPointerId = MotionEvent.INVALID_POINTER_ID
                    downPointerId = MotionEvent.INVALID_POINTER_ID
                    NativeBridge.setMoveAxes(0f, 0f)
                    NativeBridge.setVerticalAxis(0f)
                } else {
                    when (pointerId) {
                        movePointerId -> {
                            movePointerId = MotionEvent.INVALID_POINTER_ID
                            NativeBridge.setMoveAxes(0f, 0f)
                        }
                        lookPointerId -> {
                            lookPointerId = MotionEvent.INVALID_POINTER_ID
                        }
                        upPointerId -> {
                            upPointerId = MotionEvent.INVALID_POINTER_ID
                            updateVerticalAxis()
                        }
                        downPointerId -> {
                            downPointerId = MotionEvent.INVALID_POINTER_ID
                            updateVerticalAxis()
                        }
                    }
                }
                invalidate()
            }
        }
        return true
    }

    private fun updateVerticalAxis() {
        val up = if (upPointerId != MotionEvent.INVALID_POINTER_ID) 1f else 0f
        val down = if (downPointerId != MotionEvent.INVALID_POINTER_ID) -1f else 0f
        NativeBridge.setVerticalAxis(up + down)
    }

    private fun isInsideCircle(px: Float, py: Float, cx: Float, cy: Float, r: Float): Boolean {
        val dx = px - cx
        val dy = py - cy
        return (dx * dx + dy * dy) <= (r * r)
    }
}
