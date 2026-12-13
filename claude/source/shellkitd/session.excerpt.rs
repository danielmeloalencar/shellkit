// EXCERPT ONLY — not a complete/compilable source file.
// Origin: shellkit crates/shellkitd/src/session.rs @ 29f6ae78e1a727656b61db93386b2b28e2178b2b
// --- original lines 213-293 ---
/// Sequência de ciclo de vida isolada do KMS para testar pausa, retomada e
/// encerramento sem abrir dispositivos reais.
trait SessionDevices {
    fn suspend_input(&mut self);
    fn resume_input(&mut self) -> Result<(), String>;
    fn pause_drm(&mut self);
    fn activate_drm(&mut self, reset: bool) -> Result<(), String>;
}

struct DrmSessionDevices<'a> {
    libinput: &'a mut Libinput,
    drm: &'a mut DrmDevice,
}

impl SessionDevices for DrmSessionDevices<'_> {
    fn suspend_input(&mut self) {
        self.libinput.suspend();
    }

    fn resume_input(&mut self) -> Result<(), String> {
        self.libinput
            .resume()
            .map_err(|_| "o backend não fornece detalhe do erro".to_string())
    }

    fn pause_drm(&mut self) {
        self.drm.pause();
    }

    fn activate_drm(&mut self, reset: bool) -> Result<(), String> {
        self.drm.activate(reset).map_err(|err| err.to_string())
    }
}

fn pause_session(devices: &mut impl SessionDevices, active: &RefCell<bool>) {
    devices.suspend_input();
    devices.pause_drm();
    *active.borrow_mut() = false;
}

/// Encerramento não é uma troca de VT: se a sessão ainda está ativa, o Drop do
/// DrmDevice precisa restaurar o KMS e liberar master uma única vez. Se já houve
/// PauseSession, a pausa correspondente já foi feita; repetir também seria erro.
fn shutdown_session(devices: &mut impl SessionDevices, active: &RefCell<bool>) {
    devices.suspend_input();
    *active.borrow_mut() = false;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TeardownStep {
    RemoveDrmSource,
    ClearOutputs,
    DropDrmDevice,
    RemoveSessionSource,
}

/// O notifier da libseat é o dono forte da sessão. Ele precisa sobreviver até o
/// último Arc do dispositivo DRM ser destruído, ou a restauração KMS perde o
/// master e falha com EACCES.
fn ordered_teardown(mut apply: impl FnMut(TeardownStep)) {
    apply(TeardownStep::RemoveDrmSource);
    apply(TeardownStep::ClearOutputs);
    apply(TeardownStep::DropDrmDevice);
    apply(TeardownStep::RemoveSessionSource);
}

fn activate_session(devices: &mut impl SessionDevices, active: &RefCell<bool>) {
    *active.borrow_mut() = false;
    if let Err(err) = devices.resume_input() {
        crate::log!("[m4] libinput resume falhou: {err}");
    }
    // Recuperar master não restaura o modeset deixado pela outra VT. O reset
    // faz o próximo queue_buffer religar as saídas, como o Relight do Domicile.
    match devices.activate_drm(true) {
        Ok(()) => {
            *active.borrow_mut() = true;
            crate::log!("[m4] sessão reativada; DRM master readquirido e modeset rearmado");
        }
        Err(err) => crate::log!("[m4] DRM activate falhou: {err}"),
    }
}
// --- original lines 350-540 ---
impl DrmBackend {
    pub fn new(
        event_loop: &LoopHandle<'static, ()>,
        metrics: Arc<MetricsCollector>,
    ) -> Result<Self, String> {
        let (mut session, session_notifier) =
            LibSeatSession::new().map_err(|err| format!("libseat: {err}"))?;
        let seat_name = session.seat();
        crate::log!(
            "[m4] libseat seat={seat_name} active={}",
            session.is_active()
        );

        let gpu_path = primary_gpu(&seat_name)
            .map_err(|err| format!("primary_gpu: {err}"))?
            .or_else(|| {
                all_gpus(&seat_name)
                    .ok()
                    .and_then(|mut gpus| gpus.drain(..).next())
            })
            .ok_or_else(|| "nenhuma GPU DRM encontrada no seat".to_string())?;
        let node = DrmNode::from_path(&gpu_path)
            .map_err(|err| format!("DrmNode {}: {err}", gpu_path.display()))?;
        crate::log!("[m4] DRM primário node={node} path={}", gpu_path.display());
        let render_node_path = node
            .dev_path_with_type(NodeType::Render)
            .ok_or_else(|| format!("sem render node para {}", gpu_path.display()))?;
        crate::log!("[m4] render node path={}", render_node_path.display());
        grant_render_node_access(&render_node_path);

        let fd = session
            .open(
                &gpu_path,
                OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NONBLOCK,
            )
            .map_err(|err| format!("abrir DRM {}: {err}", gpu_path.display()))?;
        let fd = DrmDeviceFd::new(DeviceFd::from(fd));
        let (mut drm, drm_notifier) =
            DrmDevice::new(fd.clone(), false).map_err(|err| format!("DrmDevice: {err}"))?;
        let gbm = GbmDevice::new(fd.clone()).map_err(|err| format!("GbmDevice: {err}"))?;

        let display =
            unsafe { EGLDisplay::new(gbm.clone()) }.map_err(|err| format!("EGLDisplay: {err}"))?;
        let egl_context = EGLContext::new(&display).map_err(|err| format!("EGLContext: {err}"))?;
        let renderer = unsafe { GlesRenderer::new(egl_context) }
            .map_err(|err| format!("GlesRenderer: {err}"))?;

        let mut scanner: DrmScanner<SimpleCrtcMapper> = DrmScanner::new();
        let scan = scanner
            .scan_connectors(&drm)
            .map_err(|err| format!("scan_connectors: {err}"))?;
        let mut connected = scan
            .into_iter()
            .filter_map(|event| match event {
                DrmScanEvent::Connected {
                    connector,
                    crtc: Some(crtc),
                } => Some((connector, crtc)),
                _ => None,
            })
            .collect::<Vec<_>>();
        connected.sort_by_key(|(connector, _)| {
            (
                connector.interface().as_str().to_string(),
                connector.interface_id(),
            )
        });
        if connected.is_empty() {
            return Err("nenhum conector DRM conectado com CRTC disponível".to_string());
        }

        let allocator = GbmAllocator::new(
            gbm.clone(),
            GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT,
        );
        let render_formats = renderer
            .egl_context()
            .dmabuf_render_formats()
            .iter()
            .copied()
            .collect::<Vec<_>>();
        let mut outputs = Vec::new();
        let mut output_by_crtc = HashMap::new();
        let mut next_x = 0;
        for (connector, crtc) in connected {
            let output_name = format!(
                "{}-{}",
                connector.interface().as_str(),
                connector.interface_id()
            );
            let mode = connector
                .modes()
                .iter()
                .find(|mode| mode.mode_type().contains(ModeTypeFlags::PREFERRED))
                .or_else(|| connector.modes().first())
                .copied()
                .ok_or_else(|| format!("conector {output_name} sem modos"))?;
            let (width, height) = mode.size();
            let size = Size::<i32, Physical>::from((width as i32, height as i32));
            let refresh_interval_ns = refresh_interval_ns(mode.vrefresh());
            crate::log!(
                "[m4] saída {} id={} pos=({},0) modo={}x{}@{}Hz interval={}ns",
                output_name,
                outputs.len(),
                next_x,
                width,
                height,
                mode.vrefresh(),
                refresh_interval_ns
            );
            let drm_surface = drm
                .create_surface(crtc, mode, &[connector.handle()])
                .map_err(|err| format!("create_surface {output_name}: {err}"))?;
            let surface = GbmBufferedSurface::new(
                drm_surface,
                allocator.clone(),
                &[Fourcc::Argb8888, Fourcc::Abgr8888],
                render_formats.clone(),
            )
            .map_err(|err| format!("GbmBufferedSurface {output_name}: {err}"))?;
            output_by_crtc.insert(crtc, outputs.len());
            metrics.set_output_interval(outputs.len() as u32, refresh_interval_ns);
            outputs.push(DrmOutput {
                name: output_name,
                crtc,
                x: next_x,
                size,
                refresh_interval_ns,
                surface: Rc::new(RefCell::new(surface)),
                pending_flag: Arc::new(AtomicBool::new(false)),
            });
            next_x = next_x.saturating_add(size.w);
        }
        let size = Size::from((
            next_x,
            outputs
                .iter()
                .map(|output| output.size.h)
                .max()
                .unwrap_or(1),
        ));

        let inputs = Rc::new(RefCell::new(Vec::new()));
        let pointer = Rc::new(RefCell::new((size.w as f64 / 2.0, size.h as f64 / 2.0)));
        let active = Rc::new(RefCell::new(true));
        let mut libinput = Libinput::new_with_udev::<LibinputSessionInterface<LibSeatSession>>(
            session.clone().into(),
        );
        libinput
            .udev_assign_seat(&seat_name)
            .map_err(|_| format!("libinput udev_assign_seat {seat_name} falhou"))?;
        let libinput_backend = LibinputInputBackend::new(libinput.clone());
        let mut sources = Vec::new();

        let active_session = active.clone();
        let drm = Rc::new(RefCell::new(drm));
        // O callback não pode possuir o último Rc: no encerramento, o backend
        // precisa destruir o DrmDevice antes de remover o notifier da libseat.
        let drm_session = Rc::downgrade(&drm);
        let mut session_libinput = libinput.clone();
        let session_source = event_loop
            .insert_source(session_notifier, move |event, _, _| {
                let Some(drm_session) = drm_session.upgrade() else {
                    return;
                };
                let mut drm = drm_session.borrow_mut();
                let mut devices = DrmSessionDevices {
                    libinput: &mut session_libinput,
                    drm: &mut drm,
                };
                match event {
                    SessionEvent::PauseSession => {
                        pause_session(&mut devices, &active_session);
                        crate::log!("[m4] sessão pausada; DRM master liberado");
                    }
                    SessionEvent::ActivateSession => {
                        activate_session(&mut devices, &active_session);
                    }
                }
            })
            .map_err(|err| format!("registrar libseat notifier: {err}"))?;

        let input_queue = inputs.clone();
        let logical_size = Size::<i32, smithay::utils::Logical>::from((size.w, size.h));
        sources.push(
            event_loop
                .insert_source(libinput_backend, move |event, _, _| {
                    let mut queue = input_queue.borrow_mut();
                    match event {
                        InputEvent::Keyboard { event } => {
                            use smithay::backend::input::KeyboardKeyEvent;
// --- original lines 946-966 ---
impl Drop for DrmBackend {
    fn drop(&mut self) {
        revoke_render_node_access(&self.render_node_path);
        if let Some(drm) = self.drm.as_ref() {
            let mut drm = drm.borrow_mut();
            let mut devices = DrmSessionDevices {
                libinput: &mut self.libinput,
                drm: &mut drm,
            };
            shutdown_session(&mut devices, &self.active);
        }
        ordered_teardown(|step| match step {
            TeardownStep::RemoveDrmSource => self.event_loop.remove(self.drm_source),
            TeardownStep::ClearOutputs => self.outputs.clear(),
            TeardownStep::DropDrmDevice => {
                drop(self.drm.take());
                crate::log!("[m4] DRM destruído com notifier da libseat presente");
            }
            TeardownStep::RemoveSessionSource => self.event_loop.remove(self.session_source),
        });
    }
// --- original lines 1035-1068 ---
    #[test]
    fn pausa_e_encerramento_liberam_input_antes_do_drm() {
        let active = RefCell::new(true);
        let mut devices = FakeDevices::default();
        pause_session(&mut devices, &active);
        assert_eq!(devices.calls, ["input:suspend", "drm:pause"]);
        assert!(!*active.borrow());
    }

    #[test]
    fn encerramento_nao_pausa_drm_antes_do_drop_restaurar_kms() {
        for initially_active in [true, false] {
            let active = RefCell::new(initially_active);
            let mut devices = FakeDevices::default();
            shutdown_session(&mut devices, &active);
            assert_eq!(devices.calls, ["input:suspend"]);
            assert!(!*active.borrow());
        }
    }

    #[test]
    fn teardown_destroi_drm_antes_de_liberar_a_sessao() {
        let mut steps = Vec::new();
        ordered_teardown(|step| steps.push(step));
        assert_eq!(
            steps,
            [
                TeardownStep::RemoveDrmSource,
                TeardownStep::ClearOutputs,
                TeardownStep::DropDrmDevice,
                TeardownStep::RemoveSessionSource,
            ]
        );
    }
