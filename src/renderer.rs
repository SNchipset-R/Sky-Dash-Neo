use crate::draw::{DrawList, SpriteVertex};
use ash::{khr, vk, Device, Entry, Instance};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use std::ffi::{c_void, CStr};
use std::path::Path;

const SPRITE_VERT_SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/sprite.vert.spv"));
const WORLD_FRAG_SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/world.frag.spv"));
const UI_FRAG_SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/sprite.frag.spv"));

const MAX_FRAMES: usize = 2;
const MAX_VERTS_TOTAL: usize = 96_000;
const TEX_SLOTS: usize = 8;

struct GpuBuf {
    buf: vk::Buffer,
    mem: vk::DeviceMemory,
    size: vk::DeviceSize,
    mapped: *mut c_void,
    coherent: bool,
}

struct GpuTex {
    img: vk::Image,
    mem: vk::DeviceMemory,
    view: vk::ImageView,
}

struct FrameSync {
    cmd: vk::CommandBuffer,
    fence: vk::Fence,
    img_avail: vk::Semaphore,
    vb: GpuBuf,
}

/// Universal Vulkan 1.0+ 2D Sprite, SDF Glass UI, & Additive Glow Renderer (Desktop Linux & Android).
pub struct Vulkan2D {
    _entry: Entry,
    instance: Instance,
    surface_loader: Option<khr::surface::Instance>,
    surface: vk::SurfaceKHR,
    phys: vk::PhysicalDevice,
    pub gpu_name: String,
    device: Device,
    queue: vk::Queue,
    mem_props: vk::PhysicalDeviceMemoryProperties,
    swapchain_loader: Option<khr::swapchain::Device>,
    swapchain: vk::SwapchainKHR,
    sc_images: Vec<vk::Image>,
    sc_views: Vec<vk::ImageView>,
    framebuffers: Vec<vk::Framebuffer>,
    images_in_flight: Vec<vk::Fence>,
    render_pass: vk::RenderPass,
    offscreen: Option<GpuTex>,
    format: vk::Format,
    pub extent: vk::Extent2D,
    vsync: bool,
    headless: bool,
    cmd_pool: vk::CommandPool,
    upload_cmd: vk::CommandBuffer,
    upload_fence: vk::Fence,
    staging: GpuBuf,
    ds_layout: vk::DescriptorSetLayout,
    ds_pool: vk::DescriptorPool,
    ds: vk::DescriptorSet,
    pipe_layout: vk::PipelineLayout,
    pipe_world_alpha: vk::Pipeline,
    pipe_world_add: vk::Pipeline,
    pipe_ui_alpha: vk::Pipeline,
    pipe_ui_add: vk::Pipeline,
    sampler: vk::Sampler,
    textures: Vec<Option<GpuTex>>,
    frames: Vec<FrameSync>,
    render_done: Vec<vk::Semaphore>,
    frame_idx: usize,
}

impl Vulkan2D {
    pub unsafe fn new_windowed<W: HasDisplayHandle + HasWindowHandle>(
        window: &W,
        width: u32,
        height: u32,
        vsync: bool,
    ) -> Result<Self, String> {
        Self::init(Some(window), width, height, vsync, false)
    }

    pub unsafe fn new_headless(width: u32, height: u32) -> Result<Self, String> {
        Self::init::<winit::window::Window>(None, width, height, false, true)
    }

    unsafe fn init<W: HasDisplayHandle + HasWindowHandle>(
        window: Option<&W>,
        width: u32,
        height: u32,
        vsync: bool,
        headless: bool,
    ) -> Result<Self, String> {
        let entry = Entry::load().map_err(|e| format!("Vulkan load: {e}"))?;
        let app_info = vk::ApplicationInfo::default()
            .application_name(c"SKY DASH NEO")
            .engine_name(c"SN ENGINE 2D")
            .api_version(vk::API_VERSION_1_0);

        let mut exts = Vec::new();
        if let Some(w) = window {
            let dh = w.display_handle().map_err(|e| format!("display handle: {e}"))?;
            exts.extend_from_slice(
                ash_window::enumerate_required_extensions(dh.as_raw())
                    .map_err(|e| format!("exts: {e:?}"))?,
            );
        }
        let instance = entry
            .create_instance(
                &vk::InstanceCreateInfo::default()
                    .application_info(&app_info)
                    .enabled_extension_names(&exts),
                None,
            )
            .map_err(|e| format!("create_instance: {e:?}"))?;

        let (surface_loader, surface) = if let Some(w) = window {
            let dh = w.display_handle().map_err(|e| format!("dh: {e}"))?;
            let wh = w.window_handle().map_err(|e| format!("wh: {e}"))?;
            let surf = ash_window::create_surface(&entry, &instance, dh.as_raw(), wh.as_raw(), None)
                .map_err(|e| format!("create_surface: {e:?}"))?;
            (Some(khr::surface::Instance::new(&entry, &instance)), surf)
        } else {
            (None, vk::SurfaceKHR::null())
        };

        let pds = instance
            .enumerate_physical_devices()
            .map_err(|e| format!("enum pds: {e:?}"))?;
        let mut best: Option<(i32, vk::PhysicalDevice, u32, String)> = None;
        for pd in pds {
            let props = instance.get_physical_device_properties(pd);
            let qfs = instance.get_physical_device_queue_family_properties(pd);
            let mut found_q = None;
            for (i, q) in qfs.iter().enumerate() {
                if !q.queue_flags.contains(vk::QueueFlags::GRAPHICS) {
                    continue;
                }
                if let Some(ref sl) = surface_loader {
                    if !sl.get_physical_device_surface_support(pd, i as u32, surface).unwrap_or(false) {
                        continue;
                    }
                }
                found_q = Some(i as u32);
                break;
            }
            let Some(qf) = found_q else { continue };
            let score = match props.device_type {
                vk::PhysicalDeviceType::DISCRETE_GPU => 1000,
                vk::PhysicalDeviceType::INTEGRATED_GPU => 500,
                _ => 100,
            };
            let name = CStr::from_ptr(props.device_name.as_ptr()).to_string_lossy().into_owned();
            if best.as_ref().map_or(true, |(bs, ..)| score > *bs) {
                best = Some((score, pd, qf, name));
            }
        }
        let (_, phys, qf, gpu_name) = best.ok_or("No Vulkan GPU found")?;
        let mem_props = instance.get_physical_device_memory_properties(phys);

        let prio = [1.0f32];
        let qinfo = [vk::DeviceQueueCreateInfo::default().queue_family_index(qf).queue_priorities(&prio)];
        let mut dev_exts = Vec::new();
        if surface != vk::SurfaceKHR::null() {
            dev_exts.push(khr::swapchain::NAME.as_ptr());
        }
        let device = instance
            .create_device(
                phys,
                &vk::DeviceCreateInfo::default()
                    .queue_create_infos(&qinfo)
                    .enabled_extension_names(&dev_exts),
                None,
            )
            .map_err(|e| format!("create_device: {e:?}"))?;
        let queue = device.get_device_queue(qf, 0);

        let cmd_pool = device
            .create_command_pool(
                &vk::CommandPoolCreateInfo::default()
                    .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER)
                    .queue_family_index(qf),
                None,
            )
            .map_err(|e| format!("cmd_pool: {e:?}"))?;
        let cmds = device
            .allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(cmd_pool)
                    .level(vk::CommandBufferLevel::PRIMARY)
                    .command_buffer_count((MAX_FRAMES + 1) as u32),
            )
            .map_err(|e| format!("alloc cmds: {e:?}"))?;
        let upload_cmd = cmds[MAX_FRAMES];
        let upload_fence = device.create_fence(&vk::FenceCreateInfo::default(), None).map_err(|e| format!("fence: {e:?}"))?;

        let (swapchain_loader, swapchain, sc_images, sc_views, offscreen, format, extent) =
            if headless {
                let ext = vk::Extent2D { width: width.max(16), height: height.max(16) };
                let fmt = vk::Format::R8G8B8A8_UNORM;
                let off = create_2d_image(
                    &device,
                    &mem_props,
                    ext,
                    fmt,
                    vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC,
                )?;
                let img = off.img;
                let view = off.view;
                (None, vk::SwapchainKHR::null(), vec![img], vec![view], Some(off), fmt, ext)
            } else {
                let (l, sc, imgs, views, fmt, ext) = create_swapchain(
                    &instance,
                    &device,
                    surface_loader.as_ref().unwrap(),
                    phys,
                    surface,
                    width,
                    height,
                    vsync,
                )?;
                (Some(l), sc, imgs, views, None, fmt, ext)
            };

        let render_pass = create_render_pass(&device, format, headless)?;
        let framebuffers = create_framebuffers(&device, render_pass, &sc_views, extent)?;
        let images_in_flight = vec![vk::Fence::null(); sc_images.len()];

        let sampler = device
            .create_sampler(
                &vk::SamplerCreateInfo::default()
                    .mag_filter(vk::Filter::LINEAR)
                    .min_filter(vk::Filter::LINEAR)
                    .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                    .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE),
                None,
            )
            .map_err(|e| format!("sampler: {e:?}"))?;

        let bindings = [vk::DescriptorSetLayoutBinding::default()
            .binding(0)
            .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
            .descriptor_count(TEX_SLOTS as u32)
            .stage_flags(vk::ShaderStageFlags::FRAGMENT)];
        let ds_layout = device
            .create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings), None)
            .map_err(|e| format!("ds_layout: {e:?}"))?;
        let ds_pool = device
            .create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default()
                    .max_sets(1)
                    .pool_sizes(&[vk::DescriptorPoolSize {
                        ty: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                        descriptor_count: TEX_SLOTS as u32,
                    }]),
                None,
            )
            .map_err(|e| format!("ds_pool: {e:?}"))?;
        let ds = device
            .allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(ds_pool)
                    .set_layouts(&[ds_layout]),
            )
            .map_err(|e| format!("alloc ds: {e:?}"))?[0];

        let pc = [vk::PushConstantRange::default()
            .stage_flags(vk::ShaderStageFlags::VERTEX)
            .offset(0)
            .size(8)];
        let pipe_layout = device
            .create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&[ds_layout])
                    .push_constant_ranges(&pc),
                None,
            )
            .map_err(|e| format!("pipe_layout: {e:?}"))?;

        let (pipe_world_alpha, pipe_world_add, pipe_ui_alpha, pipe_ui_add) =
            create_pipelines(&device, pipe_layout, render_pass)?;

        let staging = create_host_buffer(
            &device,
            &mem_props,
            16 * 1024 * 1024,
            vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::TRANSFER_DST,
        )?;

        let vb_bytes = (MAX_VERTS_TOTAL * std::mem::size_of::<SpriteVertex>()) as vk::DeviceSize;
        let mut frames = Vec::with_capacity(MAX_FRAMES);
        for i in 0..MAX_FRAMES {
            frames.push(FrameSync {
                cmd: cmds[i],
                fence: device
                    .create_fence(&vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED), None)
                    .map_err(|e| format!("fence: {e:?}"))?,
                img_avail: device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None).map_err(|e| format!("sem: {e:?}"))?,
                vb: create_host_buffer(&device, &mem_props, vb_bytes, vk::BufferUsageFlags::VERTEX_BUFFER)?,
            });
        }
        let mut render_done = Vec::with_capacity(sc_images.len());
        for _ in 0..sc_images.len() {
            render_done.push(device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None).map_err(|e| format!("sem: {e:?}"))?);
        }

        let mut engine = Self {
            _entry: entry,
            instance,
            surface_loader,
            surface,
            phys,
            gpu_name,
            device,
            queue,
            mem_props,
            swapchain_loader,
            swapchain,
            sc_images,
            sc_views,
            framebuffers,
            images_in_flight,
            render_pass,
            offscreen,
            format,
            extent,
            vsync,
            headless,
            cmd_pool,
            upload_cmd,
            upload_fence,
            staging,
            ds_layout,
            ds_pool,
            ds,
            pipe_layout,
            pipe_world_alpha,
            pipe_world_add,
            pipe_ui_alpha,
            pipe_ui_add,
            sampler,
            textures: (0..TEX_SLOTS).map(|_| None).collect(),
            frames,
            render_done,
            frame_idx: 0,
        };

        engine.upload_rgba(0, 2, 2, &[255u8; 16])?;
        let glow_px = make_radial_glow(128);
        engine.upload_rgba(1, 128, 128, &glow_px)?;
        Ok(engine)
    }

    pub unsafe fn upload_png_bytes(&mut self, slot: usize, bytes: &[u8]) -> Result<(u32, u32), String> {
        let img = image::load_from_memory(bytes)
            .map_err(|e| format!("PNG decode slot {slot}: {e}"))?
            .to_rgba8();
        let (w, h) = img.dimensions();
        self.upload_rgba(slot, w, h, &img.into_raw())?;
        Ok((w, h))
    }

    pub unsafe fn upload_rgba(&mut self, slot: usize, w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
        if slot >= TEX_SLOTS {
            return Ok(());
        }
        if rgba.len() > self.staging.size as usize {
            return Err("Texture exceeds 16 MB staging buffer".into());
        }
        std::ptr::copy_nonoverlapping(rgba.as_ptr(), self.staging.mapped as *mut u8, rgba.len());
        if !self.staging.coherent {
            let _ = self.device.flush_mapped_memory_ranges(&[
                vk::MappedMemoryRange::default().memory(self.staging.mem).offset(0).size(vk::WHOLE_SIZE),
            ]);
        }

        let tex = create_2d_image(
            &self.device,
            &self.mem_props,
            vk::Extent2D { width: w.max(1), height: h.max(1) },
            vk::Format::R8G8B8A8_UNORM,
            vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::SAMPLED,
        )?;

        let d = &self.device;
        d.reset_command_buffer(self.upload_cmd, vk::CommandBufferResetFlags::empty()).map_err(|e| format!("{e:?}"))?;
        d.begin_command_buffer(
            self.upload_cmd,
            &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
        ).map_err(|e| format!("{e:?}"))?;

        transition_img(d, self.upload_cmd, tex.img, vk::ImageLayout::UNDEFINED, vk::ImageLayout::TRANSFER_DST_OPTIMAL, vk::AccessFlags::empty(), vk::AccessFlags::TRANSFER_WRITE, vk::PipelineStageFlags::TOP_OF_PIPE, vk::PipelineStageFlags::TRANSFER);
        let region = [vk::BufferImageCopy::default()
            .image_subresource(vk::ImageSubresourceLayers::default().aspect_mask(vk::ImageAspectFlags::COLOR).mip_level(0).layer_count(1))
            .image_extent(vk::Extent3D { width: w.max(1), height: h.max(1), depth: 1 })];
        d.cmd_copy_buffer_to_image(self.upload_cmd, self.staging.buf, tex.img, vk::ImageLayout::TRANSFER_DST_OPTIMAL, &region);
        transition_img(d, self.upload_cmd, tex.img, vk::ImageLayout::TRANSFER_DST_OPTIMAL, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL, vk::AccessFlags::TRANSFER_WRITE, vk::AccessFlags::SHADER_READ, vk::PipelineStageFlags::TRANSFER, vk::PipelineStageFlags::FRAGMENT_SHADER);
        d.end_command_buffer(self.upload_cmd).map_err(|e| format!("{e:?}"))?;

        d.reset_fences(&[self.upload_fence]).map_err(|e| format!("{e:?}"))?;
        let cmds = [self.upload_cmd];
        d.queue_submit(self.queue, &[vk::SubmitInfo::default().command_buffers(&cmds)], self.upload_fence).map_err(|e| format!("{e:?}"))?;
        d.wait_for_fences(&[self.upload_fence], true, u64::MAX).map_err(|e| format!("{e:?}"))?;

        if let Some(old) = self.textures[slot].take() {
            d.destroy_image_view(old.view, None);
            d.destroy_image(old.img, None);
            d.free_memory(old.mem, None);
        }
        self.textures[slot] = Some(tex);
        self.update_descriptors();
        Ok(())
    }

    unsafe fn update_descriptors(&self) {
        let fallback = self.textures[0].as_ref().unwrap().view;
        let mut infos = Vec::with_capacity(TEX_SLOTS);
        for i in 0..TEX_SLOTS {
            let v = self.textures[i].as_ref().map_or(fallback, |t| t.view);
            infos.push(
                vk::DescriptorImageInfo::default()
                    .sampler(self.sampler)
                    .image_view(v)
                    .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
            );
        }
        let writes = [vk::WriteDescriptorSet::default()
            .dst_set(self.ds)
            .dst_binding(0)
            .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
            .image_info(&infos)];
        self.device.update_descriptor_sets(&writes, &[]);
    }

    pub unsafe fn set_vsync(&mut self, vsync: bool) -> Result<(), String> {
        if self.vsync == vsync || self.headless {
            self.vsync = vsync;
            return Ok(());
        }
        self.vsync = vsync;
        self.resize(self.extent.width, self.extent.height)
    }

    pub unsafe fn resize(&mut self, width: u32, height: u32) -> Result<(), String> {
        if self.headless || width == 0 || height == 0 {
            return Ok(());
        }
        let _ = self.device.device_wait_idle();
        for &fb in &self.framebuffers { self.device.destroy_framebuffer(fb, None); }
        self.framebuffers.clear();
        for &s in &self.render_done { self.device.destroy_semaphore(s, None); }
        self.render_done.clear();
        for &v in &self.sc_views { self.device.destroy_image_view(v, None); }
        if let Some(ref l) = self.swapchain_loader {
            if self.swapchain != vk::SwapchainKHR::null() {
                l.destroy_swapchain(self.swapchain, None);
            }
        }
        let (l, sc, imgs, views, fmt, ext) = create_swapchain(
            &self.instance,
            &self.device,
            self.surface_loader.as_ref().unwrap(),
            self.phys,
            self.surface,
            width,
            height,
            self.vsync,
        )?;
        self.swapchain_loader = Some(l);
        self.swapchain = sc;
        self.sc_images = imgs;
        self.sc_views = views;
        self.format = fmt;
        self.extent = ext;
        self.images_in_flight = vec![vk::Fence::null(); self.sc_images.len()];
        self.framebuffers = create_framebuffers(&self.device, self.render_pass, &self.sc_views, ext)?;
        for _ in 0..self.sc_images.len() {
            self.render_done.push(self.device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None).map_err(|e| format!("{e:?}"))?);
        }
        Ok(())
    }

    pub unsafe fn render(&mut self, dl: &DrawList, screenshot: Option<&Path>) -> Result<bool, String> {
        let d = &self.device;
        let fi = self.frame_idx;
        let fence = self.frames[fi].fence;
        d.wait_for_fences(&[fence], true, u64::MAX).map_err(|e| format!("{e:?}"))?;

        let (img_idx, suboptimal) = if self.headless {
            (0u32, false)
        } else {
            match self.swapchain_loader.as_ref().unwrap().acquire_next_image(
                self.swapchain,
                u64::MAX,
                self.frames[fi].img_avail,
                vk::Fence::null(),
            ) {
                Ok(p) => p,
                Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => return Ok(true),
                Err(e) => return Err(format!("acquire: {e:?}")),
            }
        };

        // Ensure any prior frame still using this swapchain image & render_done semaphore has finished!
        let prev_fence = self.images_in_flight[img_idx as usize];
        if prev_fence != vk::Fence::null() && prev_fence != fence {
            d.wait_for_fences(&[prev_fence], true, u64::MAX).map_err(|e| format!("{e:?}"))?;
        }
        self.images_in_flight[img_idx as usize] = fence;
        d.reset_fences(&[fence]).map_err(|e| format!("{e:?}"))?;

        let f = &self.frames[fi];
        // Pack all 6 ordered sub-batches into ONE contiguous frame VB (single bind, zero redundant copies!):
        // 1. sky_alpha (world shader) -> 2. sky_add (sun glow BEHIND buildings!) ->
        // 3. world_alpha (city, clouds, towers, plane) -> 4. world_add (plumes, rings, explosions) ->
        // 5. ui_alpha (SDF frosted glass cards/buttons/touch pads) -> 6. ui_add (UI hover halos)
        let batches: [(&[SpriteVertex], vk::Pipeline); 6] = [
            (&dl.sky_alpha, self.pipe_world_alpha),
            (&dl.sky_add, self.pipe_world_add),
            (&dl.world_alpha, self.pipe_world_alpha),
            (&dl.world_add, self.pipe_world_add),
            (&dl.ui_alpha, self.pipe_ui_alpha),
            (&dl.ui_add, self.pipe_ui_add),
        ];
        let mut draw_ranges: [(u32, u32, vk::Pipeline); 6] = [(0, 0, vk::Pipeline::null()); 6];
        let mut cursor = 0usize;
        for (bi, (verts, pipe)) in batches.iter().enumerate() {
            let room = MAX_VERTS_TOTAL.saturating_sub(cursor);
            let cnt = verts.len().min(room);
            if cnt > 0 {
                let dst = (f.vb.mapped as *mut SpriteVertex).add(cursor);
                std::ptr::copy_nonoverlapping(verts.as_ptr(), dst, cnt);
            }
            draw_ranges[bi] = (cursor as u32, cnt as u32, *pipe);
            cursor += cnt;
        }
        if cursor > 0 && !f.vb.coherent {
            let _ = d.flush_mapped_memory_ranges(&[
                vk::MappedMemoryRange::default().memory(f.vb.mem).offset(0).size(vk::WHOLE_SIZE),
            ]);
        }

        let cmd = f.cmd;
        d.reset_command_buffer(cmd, vk::CommandBufferResetFlags::empty()).map_err(|e| format!("{e:?}"))?;
        d.begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT)).map_err(|e| format!("{e:?}"))?;

        let clear = [vk::ClearValue {
            color: vk::ClearColorValue { float32: [0.03, 0.08, 0.18, 1.0] },
        }];
        let rp_begin = vk::RenderPassBeginInfo::default()
            .render_pass(self.render_pass)
            .framebuffer(self.framebuffers[img_idx as usize])
            .render_area(vk::Rect2D { offset: vk::Offset2D { x: 0, y: 0 }, extent: self.extent })
            .clear_values(&clear);

        d.cmd_begin_render_pass(cmd, &rp_begin, vk::SubpassContents::INLINE);
        d.cmd_set_viewport(cmd, 0, &[vk::Viewport { x: 0.0, y: 0.0, width: self.extent.width as f32, height: self.extent.height as f32, min_depth: 0.0, max_depth: 1.0 }]);
        d.cmd_set_scissor(cmd, 0, &[vk::Rect2D { offset: vk::Offset2D { x: 0, y: 0 }, extent: self.extent }]);

        let inv_scr = [1.0f32 / self.extent.width.max(1) as f32, 1.0f32 / self.extent.height.max(1) as f32];
        d.cmd_push_constants(cmd, self.pipe_layout, vk::ShaderStageFlags::VERTEX, 0, bytemuck::bytes_of(&inv_scr));
        d.cmd_bind_descriptor_sets(cmd, vk::PipelineBindPoint::GRAPHICS, self.pipe_layout, 0, &[self.ds], &[]);

        if cursor > 0 {
            d.cmd_bind_vertex_buffers(cmd, 0, &[f.vb.buf], &[0]);
            let mut cur_pipe = vk::Pipeline::null();
            for &(first, count, pipe) in &draw_ranges {
                if count == 0 {
                    continue;
                }
                if pipe != cur_pipe {
                    d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, pipe);
                    cur_pipe = pipe;
                }
                d.cmd_draw(cmd, count, 1, first, 0);
            }
        }
        d.cmd_end_render_pass(cmd);

        if screenshot.is_some() {
            let target_img = self.sc_images[img_idx as usize];
            let post_layout = if self.headless { vk::ImageLayout::TRANSFER_SRC_OPTIMAL } else { vk::ImageLayout::PRESENT_SRC_KHR };
            if !self.headless {
                transition_img(d, cmd, target_img, post_layout, vk::ImageLayout::TRANSFER_SRC_OPTIMAL, vk::AccessFlags::COLOR_ATTACHMENT_WRITE, vk::AccessFlags::TRANSFER_READ, vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT, vk::PipelineStageFlags::TRANSFER);
            }
            let reg = [vk::BufferImageCopy::default()
                .image_subresource(vk::ImageSubresourceLayers::default().aspect_mask(vk::ImageAspectFlags::COLOR).mip_level(0).layer_count(1))
                .image_extent(vk::Extent3D { width: self.extent.width, height: self.extent.height, depth: 1 })];
            d.cmd_copy_image_to_buffer(cmd, target_img, vk::ImageLayout::TRANSFER_SRC_OPTIMAL, self.staging.buf, &reg);
            if !self.headless {
                transition_img(d, cmd, target_img, vk::ImageLayout::TRANSFER_SRC_OPTIMAL, vk::ImageLayout::PRESENT_SRC_KHR, vk::AccessFlags::TRANSFER_READ, vk::AccessFlags::empty(), vk::PipelineStageFlags::TRANSFER, vk::PipelineStageFlags::BOTTOM_OF_PIPE);
            }
        }

        d.end_command_buffer(cmd).map_err(|e| format!("{e:?}"))?;

        let cmds = [cmd];
        if self.headless {
            d.queue_submit(self.queue, &[vk::SubmitInfo::default().command_buffers(&cmds)], fence).map_err(|e| format!("{e:?}"))?;
        } else {
            let ws = [f.img_avail];
            let st = [vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT];
            let ss = [self.render_done[img_idx as usize]];
            d.queue_submit(self.queue, &[vk::SubmitInfo::default().wait_semaphores(&ws).wait_dst_stage_mask(&st).command_buffers(&cmds).signal_semaphores(&ss)], fence).map_err(|e| format!("{e:?}"))?;
        }

        if let Some(path) = screenshot {
            d.wait_for_fences(&[fence], true, u64::MAX).map_err(|e| format!("{e:?}"))?;
            self.write_png(path)?;
        }

        let mut need_resize = suboptimal;
        if !self.headless {
            let scs = [self.swapchain];
            let idxs = [img_idx];
            let ws = [self.render_done[img_idx as usize]];
            match self.swapchain_loader.as_ref().unwrap().queue_present(self.queue, &vk::PresentInfoKHR::default().wait_semaphores(&ws).swapchains(&scs).image_indices(&idxs)) {
                Ok(sub) => need_resize |= sub,
                Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => need_resize = true,
                Err(e) => return Err(format!("present: {e:?}")),
            }
        }

        self.frame_idx = (self.frame_idx + 1) % MAX_FRAMES;
        Ok(need_resize)
    }

    unsafe fn write_png(&self, path: &Path) -> Result<(), String> {
        let n = (self.extent.width as usize) * (self.extent.height as usize) * 4;
        let raw = std::slice::from_raw_parts(self.staging.mapped as *const u8, n);
        let mut rgba = raw.to_vec();
        let swizzle = matches!(self.format, vk::Format::B8G8R8A8_UNORM | vk::Format::B8G8R8A8_SRGB);
        for px in rgba.chunks_exact_mut(4) {
            if swizzle { px.swap(0, 2); }
            px[3] = 255;
        }
        let file = std::fs::File::create(path).map_err(|e| format!("{e}"))?;
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), self.extent.width, self.extent.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().map_err(|e| format!("{e}"))?;
        w.write_image_data(&rgba).map_err(|e| format!("{e}"))?;
        Ok(())
    }
}

impl Drop for Vulkan2D {
    fn drop(&mut self) {
        unsafe {
            let _ = self.device.device_wait_idle();
            for &fb in &self.framebuffers { self.device.destroy_framebuffer(fb, None); }
            for &s in &self.render_done { self.device.destroy_semaphore(s, None); }
            for f in &self.frames {
                self.device.destroy_fence(f.fence, None);
                self.device.destroy_semaphore(f.img_avail, None);
                destroy_buf(&self.device, &f.vb);
            }
            self.device.destroy_fence(self.upload_fence, None);
            destroy_buf(&self.device, &self.staging);
            for t in self.textures.iter().flatten() {
                self.device.destroy_image_view(t.view, None);
                self.device.destroy_image(t.img, None);
                self.device.free_memory(t.mem, None);
            }
            self.device.destroy_sampler(self.sampler, None);
            self.device.destroy_pipeline(self.pipe_world_alpha, None);
            self.device.destroy_pipeline(self.pipe_world_add, None);
            self.device.destroy_pipeline(self.pipe_ui_alpha, None);
            self.device.destroy_pipeline(self.pipe_ui_add, None);
            self.device.destroy_pipeline_layout(self.pipe_layout, None);
            self.device.destroy_render_pass(self.render_pass, None);
            self.device.destroy_descriptor_pool(self.ds_pool, None);
            self.device.destroy_descriptor_set_layout(self.ds_layout, None);
            if let Some(ref o) = self.offscreen {
                self.device.destroy_image_view(o.view, None);
                self.device.destroy_image(o.img, None);
                self.device.free_memory(o.mem, None);
            } else {
                for &v in &self.sc_views { self.device.destroy_image_view(v, None); }
                if let Some(ref l) = self.swapchain_loader {
                    if self.swapchain != vk::SwapchainKHR::null() { l.destroy_swapchain(self.swapchain, None); }
                }
            }
            self.device.destroy_command_pool(self.cmd_pool, None);
            self.device.destroy_device(None);
            if let Some(ref sl) = self.surface_loader {
                if self.surface != vk::SurfaceKHR::null() { sl.destroy_surface(self.surface, None); }
            }
            self.instance.destroy_instance(None);
        }
    }
}

unsafe fn create_render_pass(d: &Device, fmt: vk::Format, headless: bool) -> Result<vk::RenderPass, String> {
    let final_layout = if headless {
        vk::ImageLayout::TRANSFER_SRC_OPTIMAL
    } else {
        vk::ImageLayout::PRESENT_SRC_KHR
    };
    let att = [vk::AttachmentDescription::default()
        .format(fmt)
        .samples(vk::SampleCountFlags::TYPE_1)
        .load_op(vk::AttachmentLoadOp::CLEAR)
        .store_op(vk::AttachmentStoreOp::STORE)
        .stencil_load_op(vk::AttachmentLoadOp::DONT_CARE)
        .stencil_store_op(vk::AttachmentStoreOp::DONT_CARE)
        .initial_layout(vk::ImageLayout::UNDEFINED)
        .final_layout(final_layout)];
    let color_ref = [vk::AttachmentReference {
        attachment: 0,
        layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
    }];
    let subpass = [vk::SubpassDescription::default()
        .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
        .color_attachments(&color_ref)];
    let deps = [
        vk::SubpassDependency::default()
            .src_subpass(vk::SUBPASS_EXTERNAL)
            .dst_subpass(0)
            .src_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
            .dst_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
            .src_access_mask(vk::AccessFlags::empty())
            .dst_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE),
        vk::SubpassDependency::default()
            .src_subpass(0)
            .dst_subpass(vk::SUBPASS_EXTERNAL)
            .src_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
            .dst_stage_mask(vk::PipelineStageFlags::BOTTOM_OF_PIPE)
            .src_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)
            .dst_access_mask(vk::AccessFlags::empty()),
    ];
    d.create_render_pass(
        &vk::RenderPassCreateInfo::default()
            .attachments(&att)
            .subpasses(&subpass)
            .dependencies(&deps),
        None,
    )
    .map_err(|e| format!("create_render_pass: {e:?}"))
}

unsafe fn create_framebuffers(
    d: &Device,
    rp: vk::RenderPass,
    views: &[vk::ImageView],
    ext: vk::Extent2D,
) -> Result<Vec<vk::Framebuffer>, String> {
    let mut fbs = Vec::with_capacity(views.len());
    for &v in views {
        let atts = [v];
        let fb = d
            .create_framebuffer(
                &vk::FramebufferCreateInfo::default()
                    .render_pass(rp)
                    .attachments(&atts)
                    .width(ext.width)
                    .height(ext.height)
                    .layers(1),
                None,
            )
            .map_err(|e| format!("create_framebuffer: {e:?}"))?;
        fbs.push(fb);
    }
    Ok(fbs)
}

fn find_mem(props: &vk::PhysicalDeviceMemoryProperties, bits: u32, flags: vk::MemoryPropertyFlags) -> Option<u32> {
    for i in 0..props.memory_type_count {
        if (bits & (1 << i)) != 0 && props.memory_types[i as usize].property_flags.contains(flags) {
            return Some(i);
        }
    }
    None
}

unsafe fn create_host_buffer(
    d: &Device,
    mp: &vk::PhysicalDeviceMemoryProperties,
    size: vk::DeviceSize,
    usage: vk::BufferUsageFlags,
) -> Result<GpuBuf, String> {
    let buf = d.create_buffer(&vk::BufferCreateInfo::default().size(size).usage(usage).sharing_mode(vk::SharingMode::EXCLUSIVE), None).map_err(|e| format!("{e:?}"))?;
    let req = d.get_buffer_memory_requirements(buf);
    let (mem_idx, coherent) = if let Some(i) = find_mem(mp, req.memory_type_bits, vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT) {
        (i, true)
    } else if let Some(i) = find_mem(mp, req.memory_type_bits, vk::MemoryPropertyFlags::HOST_VISIBLE) {
        (i, false)
    } else {
        return Err("No HOST_VISIBLE Vulkan memory type".into());
    };
    let mem = d.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(mem_idx), None).map_err(|e| format!("{e:?}"))?;
    d.bind_buffer_memory(buf, mem, 0).map_err(|e| format!("{e:?}"))?;
    let mapped = d.map_memory(mem, 0, size, vk::MemoryMapFlags::empty()).map_err(|e| format!("{e:?}"))?;
    Ok(GpuBuf { buf, mem, size, mapped, coherent })
}

unsafe fn destroy_buf(d: &Device, b: &GpuBuf) {
    if !b.mapped.is_null() { d.unmap_memory(b.mem); }
    d.destroy_buffer(b.buf, None);
    d.free_memory(b.mem, None);
}

unsafe fn create_2d_image(d: &Device, mp: &vk::PhysicalDeviceMemoryProperties, ext: vk::Extent2D, fmt: vk::Format, usage: vk::ImageUsageFlags) -> Result<GpuTex, String> {
    let img = d.create_image(&vk::ImageCreateInfo::default().image_type(vk::ImageType::TYPE_2D).format(fmt).extent(vk::Extent3D { width: ext.width, height: ext.height, depth: 1 }).mip_levels(1).array_layers(1).samples(vk::SampleCountFlags::TYPE_1).tiling(vk::ImageTiling::OPTIMAL).usage(usage).sharing_mode(vk::SharingMode::EXCLUSIVE), None).map_err(|e| format!("{e:?}"))?;
    let req = d.get_image_memory_requirements(img);
    let mem_idx = find_mem(mp, req.memory_type_bits, vk::MemoryPropertyFlags::DEVICE_LOCAL)
        .or_else(|| find_mem(mp, req.memory_type_bits, vk::MemoryPropertyFlags::empty()))
        .ok_or("No image memory type")?;
    let mem = d.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(mem_idx), None).map_err(|e| format!("{e:?}"))?;
    d.bind_image_memory(img, mem, 0).map_err(|e| format!("{e:?}"))?;
    let view = d.create_image_view(&vk::ImageViewCreateInfo::default().image(img).view_type(vk::ImageViewType::TYPE_2D).format(fmt).subresource_range(vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1)), None).map_err(|e| format!("{e:?}"))?;
    Ok(GpuTex { img, mem, view })
}

unsafe fn create_swapchain(
    instance: &Instance,
    device: &Device,
    sl: &khr::surface::Instance,
    phys: vk::PhysicalDevice,
    surface: vk::SurfaceKHR,
    width: u32,
    height: u32,
    vsync: bool,
) -> Result<(khr::swapchain::Device, vk::SwapchainKHR, Vec<vk::Image>, Vec<vk::ImageView>, vk::Format, vk::Extent2D), String> {
    let caps = sl.get_physical_device_surface_capabilities(phys, surface).map_err(|e| format!("{e:?}"))?;
    let fmts = sl.get_physical_device_surface_formats(phys, surface).map_err(|e| format!("{e:?}"))?;
    let pms = sl.get_physical_device_surface_present_modes(phys, surface).map_err(|e| format!("{e:?}"))?;
    let sfmt = fmts
        .iter()
        .copied()
        .find(|f| matches!(f.format, vk::Format::R8G8B8A8_UNORM | vk::Format::B8G8R8A8_UNORM))
        .unwrap_or(fmts[0]);

    let pm = if cfg!(target_os = "android") {
        // Android SurfaceFlinger always prefers FIFO or MAILBOX (avoid IMMEDIATE tearing/rejections)
        if !vsync && pms.contains(&vk::PresentModeKHR::MAILBOX) {
            vk::PresentModeKHR::MAILBOX
        } else {
            vk::PresentModeKHR::FIFO
        }
    } else if !vsync && pms.contains(&vk::PresentModeKHR::MAILBOX) {
        vk::PresentModeKHR::MAILBOX
    } else if !vsync && pms.contains(&vk::PresentModeKHR::IMMEDIATE) {
        vk::PresentModeKHR::IMMEDIATE
    } else {
        vk::PresentModeKHR::FIFO
    };

    let ext = if caps.current_extent.width != u32::MAX && caps.current_extent.width > 0 && caps.current_extent.height > 0 {
        caps.current_extent
    } else {
        vk::Extent2D {
            width: width.max(16).clamp(caps.min_image_extent.width.max(1), caps.max_image_extent.width.max(1)),
            height: height.max(16).clamp(caps.min_image_extent.height.max(1), caps.max_image_extent.height.max(1)),
        }
    };
    let mut cnt = if cfg!(target_os = "android") {
        caps.min_image_count.max(3)
    } else {
        caps.min_image_count + 1
    };
    if caps.max_image_count > 0 && cnt > caps.max_image_count { cnt = caps.max_image_count; }
    let mut usage = vk::ImageUsageFlags::COLOR_ATTACHMENT;
    if !cfg!(target_os = "android") && caps.supported_usage_flags.contains(vk::ImageUsageFlags::TRANSFER_SRC) {
        usage |= vk::ImageUsageFlags::TRANSFER_SRC;
    }

    let composite_alpha = [
        vk::CompositeAlphaFlagsKHR::OPAQUE,
        vk::CompositeAlphaFlagsKHR::INHERIT,
        vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED,
        vk::CompositeAlphaFlagsKHR::POST_MULTIPLIED,
    ]
    .into_iter()
    .find(|&a| caps.supported_composite_alpha.contains(a))
    .unwrap_or(vk::CompositeAlphaFlagsKHR::OPAQUE);

    let pre_transform = if caps.supported_transforms.contains(vk::SurfaceTransformFlagsKHR::IDENTITY) {
        vk::SurfaceTransformFlagsKHR::IDENTITY
    } else {
        caps.current_transform
    };

    let loader = khr::swapchain::Device::new(instance, device);
    let sc = loader
        .create_swapchain(
            &vk::SwapchainCreateInfoKHR::default()
                .surface(surface)
                .min_image_count(cnt)
                .image_format(sfmt.format)
                .image_color_space(sfmt.color_space)
                .image_extent(ext)
                .image_array_layers(1)
                .image_usage(usage)
                .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
                .pre_transform(pre_transform)
                .composite_alpha(composite_alpha)
                .present_mode(pm)
                .clipped(true),
            None,
        )
        .map_err(|e| format!("create_swapchain: {e:?}"))?;
    let imgs = loader.get_swapchain_images(sc).map_err(|e| format!("{e:?}"))?;
    let mut views = Vec::with_capacity(imgs.len());
    for &img in &imgs {
        views.push(
            device
                .create_image_view(
                    &vk::ImageViewCreateInfo::default()
                        .image(img)
                        .view_type(vk::ImageViewType::TYPE_2D)
                        .format(sfmt.format)
                        .subresource_range(
                            vk::ImageSubresourceRange::default()
                                .aspect_mask(vk::ImageAspectFlags::COLOR)
                                .level_count(1)
                                .layer_count(1),
                        ),
                    None,
                )
                .map_err(|e| format!("{e:?}"))?,
        );
    }
    Ok((loader, sc, imgs, views, sfmt.format, ext))
}

unsafe fn create_pipelines(d: &Device, layout: vk::PipelineLayout, render_pass: vk::RenderPass) -> Result<(vk::Pipeline, vk::Pipeline, vk::Pipeline, vk::Pipeline), String> {
    let mk_mod = |bytes: &[u8]| -> Result<vk::ShaderModule, String> {
        let words: Vec<u32> = bytes.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        d.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&words), None).map_err(|e| format!("{e:?}"))
    };
    let vs = mk_mod(SPRITE_VERT_SPV)?;
    let fs_world = mk_mod(WORLD_FRAG_SPV)?;
    let fs_ui = mk_mod(UI_FRAG_SPV)?;
    let stages_world = [
        vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::VERTEX).module(vs).name(c"main"),
        vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::FRAGMENT).module(fs_world).name(c"main"),
    ];
    let stages_ui = [
        vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::VERTEX).module(vs).name(c"main"),
        vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::FRAGMENT).module(fs_ui).name(c"main"),
    ];
    let bind = [vk::VertexInputBindingDescription::default().binding(0).stride(std::mem::size_of::<SpriteVertex>() as u32).input_rate(vk::VertexInputRate::VERTEX)];
    let attrs = [
        vk::VertexInputAttributeDescription::default().binding(0).location(0).format(vk::Format::R32G32_SFLOAT).offset(0),
        vk::VertexInputAttributeDescription::default().binding(0).location(1).format(vk::Format::R32G32_SFLOAT).offset(8),
        vk::VertexInputAttributeDescription::default().binding(0).location(2).format(vk::Format::R32G32B32A32_SFLOAT).offset(16),
        vk::VertexInputAttributeDescription::default().binding(0).location(3).format(vk::Format::R32_SFLOAT).offset(32),
    ];
    let vi = vk::PipelineVertexInputStateCreateInfo::default().vertex_binding_descriptions(&bind).vertex_attribute_descriptions(&attrs);
    let ia = vk::PipelineInputAssemblyStateCreateInfo::default().topology(vk::PrimitiveTopology::TRIANGLE_LIST);
    let vp = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
    let rast = vk::PipelineRasterizationStateCreateInfo::default().polygon_mode(vk::PolygonMode::FILL).cull_mode(vk::CullModeFlags::NONE).line_width(1.0);
    let ms = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(vk::SampleCountFlags::TYPE_1);
    let ds = vk::PipelineDepthStencilStateCreateInfo::default().depth_test_enable(false).depth_write_enable(false);
    let dyn_s = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
    let dy = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dyn_s);

    let alpha_att = [vk::PipelineColorBlendAttachmentState::default()
        .color_write_mask(vk::ColorComponentFlags::RGBA)
        .blend_enable(true)
        .src_color_blend_factor(vk::BlendFactor::SRC_ALPHA)
        .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
        .color_blend_op(vk::BlendOp::ADD)
        .src_alpha_blend_factor(vk::BlendFactor::ONE)
        .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
        .alpha_blend_op(vk::BlendOp::ADD)];
    let add_att = [vk::PipelineColorBlendAttachmentState::default()
        .color_write_mask(vk::ColorComponentFlags::RGBA)
        .blend_enable(true)
        .src_color_blend_factor(vk::BlendFactor::SRC_ALPHA)
        .dst_color_blend_factor(vk::BlendFactor::ONE)
        .color_blend_op(vk::BlendOp::ADD)
        .src_alpha_blend_factor(vk::BlendFactor::ONE)
        .dst_alpha_blend_factor(vk::BlendFactor::ONE)
        .alpha_blend_op(vk::BlendOp::ADD)];

    let cb_a = vk::PipelineColorBlendStateCreateInfo::default().attachments(&alpha_att);
    let cb_add = vk::PipelineColorBlendStateCreateInfo::default().attachments(&add_att);

    let p_wa = vk::GraphicsPipelineCreateInfo::default().stages(&stages_world).vertex_input_state(&vi).input_assembly_state(&ia).viewport_state(&vp).rasterization_state(&rast).multisample_state(&ms).depth_stencil_state(&ds).color_blend_state(&cb_a).dynamic_state(&dy).layout(layout).render_pass(render_pass).subpass(0);
    let p_wadd = vk::GraphicsPipelineCreateInfo::default().stages(&stages_world).vertex_input_state(&vi).input_assembly_state(&ia).viewport_state(&vp).rasterization_state(&rast).multisample_state(&ms).depth_stencil_state(&ds).color_blend_state(&cb_add).dynamic_state(&dy).layout(layout).render_pass(render_pass).subpass(0);
    let p_ua = vk::GraphicsPipelineCreateInfo::default().stages(&stages_ui).vertex_input_state(&vi).input_assembly_state(&ia).viewport_state(&vp).rasterization_state(&rast).multisample_state(&ms).depth_stencil_state(&ds).color_blend_state(&cb_a).dynamic_state(&dy).layout(layout).render_pass(render_pass).subpass(0);
    let p_uadd = vk::GraphicsPipelineCreateInfo::default().stages(&stages_ui).vertex_input_state(&vi).input_assembly_state(&ia).viewport_state(&vp).rasterization_state(&rast).multisample_state(&ms).depth_stencil_state(&ds).color_blend_state(&cb_add).dynamic_state(&dy).layout(layout).render_pass(render_pass).subpass(0);

    let pipes = d.create_graphics_pipelines(vk::PipelineCache::null(), &[p_wa, p_wadd, p_ua, p_uadd], None).map_err(|(_, e)| format!("{e:?}"))?;
    d.destroy_shader_module(vs, None);
    d.destroy_shader_module(fs_world, None);
    d.destroy_shader_module(fs_ui, None);
    Ok((pipes[0], pipes[1], pipes[2], pipes[3]))
}

unsafe fn transition_img(d: &Device, cmd: vk::CommandBuffer, img: vk::Image, old: vk::ImageLayout, new: vk::ImageLayout, src_a: vk::AccessFlags, dst_a: vk::AccessFlags, src_s: vk::PipelineStageFlags, dst_s: vk::PipelineStageFlags) {
    let b = [vk::ImageMemoryBarrier::default()
        .old_layout(old)
        .new_layout(new)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .image(img)
        .subresource_range(vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1))
        .src_access_mask(src_a)
        .dst_access_mask(dst_a)];
    d.cmd_pipeline_barrier(cmd, src_s, dst_s, vk::DependencyFlags::empty(), &[], &[], &b);
}

fn make_radial_glow(size: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    let c = (size as f32 - 1.0) * 0.5;
    for y in 0..size {
        for x in 0..size {
            let dx = (x as f32 - c) / c;
            let dy = (y as f32 - c) / c;
            let r = (dx * dx + dy * dy).sqrt().clamp(0.0, 1.0);
            let a = (1.0 - r).powf(2.4);
            out.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
        }
    }
    out
}
