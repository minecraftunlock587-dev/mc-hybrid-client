mod bridge;
mod camera;
mod chunk;
mod renderer;

use std::time::Instant;

use jni::objects::{JByteBuffer, JClass, JObject};
use jni::sys::{jint, jlong};
use jni::JNIEnv;

use crate::bridge::SharedBufferView;
use crate::camera::Camera;
use crate::renderer::Renderer;

struct EngineState {
    renderer: Renderer,
    camera: Camera,
    shared_input: SharedBufferView,
    last_frame: Instant,
}

fn init_logging() {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("McCore"),
    );
}

#[no_mangle]
pub extern "system" fn Java_com_mchybrid_client_NativeBridge_nativeCreate(
    env: JNIEnv,
    _class: JClass,
    surface: JObject,
    width: jint,
    height: jint,
    shared_buffer: JByteBuffer,
) -> jlong {
    init_logging();

    let raw_buf = match env.get_direct_buffer_address(&shared_buffer) {
        Ok(ptr) => ptr,
        Err(e) => {
            log::error!("Failed to get DirectByteBuffer address: {e}");
            return 0;
        }
    };
    let buf_cap = match env.get_direct_buffer_capacity(&shared_buffer) {
        Ok(cap) => cap,
        Err(e) => {
            log::error!("Failed to get DirectByteBuffer capacity: {e}");
            return 0;
        }
    };

    let shared_input = match unsafe { SharedBufferView::from_raw(raw_buf, buf_cap) } {
        Some(view) => view,
        None => {
            log::error!("Invalid DirectByteBuffer (capacity={buf_cap})");
            return 0;
        }
    };

    let native_window = unsafe {
        ndk_sys::ANativeWindow_fromSurface(
            env.get_raw() as *mut ndk_sys::JNIEnv,
            surface.as_raw() as ndk_sys::jobject,
        )
    };
    if native_window.is_null() {
        log::error!("ANativeWindow_fromSurface returned null");
        return 0;
    }

    let w = width.max(1) as u32;
    let h = height.max(1) as u32;

    let renderer = match unsafe { Renderer::new(native_window, w, h) } {
        Ok(r) => r,
        Err(e) => {
            log::error!("Renderer init failed: {e}");
            return 0;
        }
    };

    log::info!("McCore Vulkan engine initialized ({w}x{h})");

    let state = Box::new(EngineState {
        renderer,
        camera: Camera::new(w, h),
        shared_input,
        last_frame: Instant::now(),
    });

    Box::into_raw(state) as jlong
}

#[no_mangle]
pub extern "system" fn Java_com_mchybrid_client_NativeBridge_nativeResize(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
    width: jint,
    height: jint,
) {
    if handle == 0 {
        return;
    }
    let state = unsafe { &mut *(handle as *mut EngineState) };
    let w = width.max(1) as u32;
    let h = height.max(1) as u32;
    state.renderer.resize(w, h);
    state.camera.resize(w, h);
}

#[no_mangle]
pub extern "system" fn Java_com_mchybrid_client_NativeBridge_nativeRenderFrame(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) {
    if handle == 0 {
        return;
    }
    let state = unsafe { &mut *(handle as *mut EngineState) };

    let now = Instant::now();
    let dt = (now - state.last_frame).as_secs_f32().clamp(0.0001, 0.1);
    state.last_frame = now;

    let input = state.shared_input.consume_input();
    state.camera.update(&input, dt);

    let view_proj = state.camera.build_view_projection_matrix();
    state.renderer.render(view_proj);
}

#[no_mangle]
pub extern "system" fn Java_com_mchybrid_client_NativeBridge_nativeDestroy(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) {
    if handle == 0 {
        return;
    }
    unsafe {
        drop(Box::from_raw(handle as *mut EngineState));
    }
    log::info!("McCore Vulkan engine destroyed cleanly");
}
