//! Windows drawn on one wgpu device for the whole test run, and drawn in
//! part: only what a check reads. On Windows the harness renders through
//! WARP, Microsoft's software renderer, whose time goes with each device
//! it sets up and with the pixels it fills, and a window at 2x is three
//! million pixels round controls of a few thousand.

use super::pixels::{Pix, one_at_a_time};
use eframe::egui_wgpu::{RenderState, Renderer, RendererOptions, ScreenDescriptor, wgpu};
use egui::epaint::{ClippedShape, PathShape};
use egui::{Color32, Id, Rect, Stroke, vec2};
use egui_kittest::Harness;
use egui_kittest::wgpu::{WgpuTestRenderer, create_render_state, default_wgpu_setup};
use project_transfer::ui::App;
use std::sync::{Arc, OnceLock, mpsc};
use std::time::Duration;

/// As long as kittest waits for a frame.
const WAIT: Duration = Duration::from_secs(10);

static DEVICE: OnceLock<RenderState> = OnceLock::new();

fn key() -> Id {
    Id::unique("what a test draws a window with")
}

/// Where the window's parts are drawn, kept from one part to the next.
fn target_key() -> Id {
    Id::unique("what a test draws a window's parts in")
}

/// A renderer for a new window: its own textures, on the device all
/// windows share. Kept with the window by `keep`.
pub fn renderer() -> (WgpuTestRenderer, RenderState) {
    let options = RendererOptions::PREDICTABLE;
    let shared = DEVICE.get_or_init(|| create_render_state(default_wgpu_setup(), options));
    let own = Renderer::new(&shared.device, shared.target_format, options);
    let state = RenderState {
        renderer: Arc::new(egui::mutex::RwLock::new(own)),
        ..shared.clone()
    };
    (WgpuTestRenderer::from_render_state(state.clone()), state)
}

/// Keeps with the window what `renderer` made for it, for `grab_near`.
pub fn keep(h: &Harness<'static, App>, state: RenderState) {
    h.ctx.data_mut(|d| d.insert_temp(key(), state));
}

/// What the window shows in `near`, to the whole pixel: the pixels a
/// picture of all of it has there, the pointer drawn as kittest draws it.
/// The window is drawn as a whole is, with each shape's clip cut down to
/// the part, so the renderer fills that part alone.
pub fn grab_near(h: &mut Harness<'static, App>, near: Rect) -> Pix {
    one_at_a_time();
    let state: RenderState = h.ctx.data(|d| d.get_temp(key())).expect("a window drawn");
    let ctx = h.ctx.clone();
    let ppp = ctx.pixels_per_point();
    let whole = ctx.content_rect().size() * ppp;
    let size = [whole.x.round() as u32, whole.y.round() as u32];
    let px = |v: f32, most: u32| (v * ppp).clamp(0.0, most as f32);
    let (left, top) = (
        px(near.left(), size[0]).floor(),
        px(near.top(), size[1]).floor(),
    );
    let (right, bottom) = (
        px(near.right(), size[0]).ceil(),
        px(near.bottom(), size[1]).ceil(),
    );
    let part = Rect::from_min_max(egui::pos2(left, top) / ppp, egui::pos2(right, bottom) / ppp);
    // What can't reach the part is left out before it is cut in triangles.
    let reach = part.expand(1.0 / ppp);
    let shown = h
        .output()
        .shapes
        .iter()
        .filter(|s| s.clip_rect.intersects(reach));
    let mut shapes: Vec<ClippedShape> = shown.cloned().collect();
    pointer(&ctx, &mut shapes);
    let mut drawn = ctx.tessellate(shapes, ppp);
    for p in &mut drawn {
        p.clip_rect = p.clip_rect.intersect(part);
    }
    drawn.retain(|p| p.clip_rect.is_positive());
    let at = [left as u32, top as u32];
    let cut = [
        (right - left).max(1.0) as u32,
        (bottom - top).max(1.0) as u32,
    ];
    let fits = |t: &wgpu::Texture| [t.width(), t.height()] == size;
    let kept = ctx.data(|d| d.get_temp::<wgpu::Texture>(target_key()));
    let target = match kept.filter(fits) {
        Some(target) => target,
        None => {
            let target = texture(&state, size);
            ctx.data_mut(|d| d.insert_temp(target_key(), target.clone()));
            target
        }
    };
    let data = draw(&state, &target, &drawn, ppp, (at, cut));
    Pix::new(at, cut, data)
}

/// A picture `size` pixels big to draw a window in.
fn texture(state: &RenderState, size: [u32; 2]) -> wgpu::Texture {
    state.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("a window drawn in part"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: state.target_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

/// kittest's pointer: a white arrow head where the pointer is.
fn pointer(ctx: &egui::Context, shapes: &mut Vec<ClippedShape>) {
    let Some(at) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let head = vec![at, at + vec2(16.0, 8.0), at + vec2(8.0, 16.0)];
    let shape = PathShape::convex_polygon(head, Color32::WHITE, Stroke::new(1.0, Color32::BLACK));
    shapes.push(ClippedShape::new(ctx.content_rect(), shape));
}

/// Draws `drawn` at `ppp` into `texture`, a window's size, as kittest
/// draws a window, and reads back the `cut` pixels from `at`.
fn draw(
    state: &RenderState,
    texture: &wgpu::Texture,
    drawn: &[egui::ClippedPrimitive],
    ppp: f32,
    (at, cut): ([u32; 2], [u32; 2]),
) -> Vec<u8> {
    let (device, queue) = (&state.device, &state.queue);
    let mut renderer = state.renderer.write();
    let screen = ScreenDescriptor {
        size_in_pixels: [texture.width(), texture.height()],
        pixels_per_point: ppp,
    };
    let mut encoder = device.create_command_encoder(&Default::default());
    let theirs = renderer.update_buffers(device, queue, &mut encoder, drawn, &screen);
    let view = texture.create_view(&Default::default());
    {
        let attachment = wgpu::RenderPassColorAttachment {
            view: &view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        };
        let pass = wgpu::RenderPassDescriptor {
            color_attachments: &[Some(attachment)],
            ..Default::default()
        };
        let mut pass = encoder.begin_render_pass(&pass).forget_lifetime();
        renderer.render(&mut pass, drawn, &screen);
    }
    // Rows are copied out padded to wgpu's alignment.
    let row = cut[0] as usize * 4;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize;
    let padded = row.div_ceil(align) * align;
    let out = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("part of a window, read back"),
        size: (padded * cut[1] as usize) as u64,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let from = wgpu::TexelCopyTextureInfo {
        origin: wgpu::Origin3d {
            x: at[0],
            y: at[1],
            z: 0,
        },
        ..texture.as_image_copy()
    };
    let into = wgpu::TexelCopyBufferInfo {
        buffer: &out,
        layout: wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(padded as u32),
            rows_per_image: None,
        },
    };
    let read = wgpu::Extent3d {
        width: cut[0],
        height: cut[1],
        depth_or_array_layers: 1,
    };
    encoder.copy_texture_to_buffer(from, into, read);
    let done = queue.submit(theirs.into_iter().chain([encoder.finish()]));
    let (tx, rx) = mpsc::channel();
    let slice = out.slice(..);
    slice.map_async(wgpu::MapMode::Read, move |r| drop(tx.send(r)));
    let wait = wgpu::PollType::Wait {
        submission_index: Some(done),
        timeout: Some(WAIT),
    };
    device.poll(wait).expect("the frame drawn");
    rx.recv().expect("mapped").expect("mapped");
    let bytes = slice.get_mapped_range().expect("read back");
    bytes
        .chunks(padded)
        .flat_map(|r| &r[..row])
        .copied()
        .collect()
}
