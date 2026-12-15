//! Roteamento de entrada do shell (SPEC 5.2/7.2, spike S6).
//!
//! A geometria lógica registrada pelo Rust é a única geometria usada por
//! padrão. Uma transformação visual só participa quando chega pelo canal
//! `surface_placements`, com `visual_only == false` e o carimbo do frame atual.
//! O placement contém o mapa output→local já calculado pela Web Platform; este
//! módulo não lê CSS nem inverte matrizes.

use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OutputPoint {
    pub x: f64,
    pub y: f64,
}

impl OutputPoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogicalRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl LogicalRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    fn is_valid(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
            && self.width > 0.0
            && self.height > 0.0
    }

    fn contains(self, point: OutputPoint) -> bool {
        point.x >= self.x
            && point.y >= self.y
            && point.x < self.x + self.width
            && point.y < self.y + self.height
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LogicalWindow {
    pub id: String,
    pub rect: LogicalRect,
    /// Maior valor recebe o hit-test primeiro.
    pub z_index: i32,
}

/// Único payload aceito para transformar o hit-test fora da geometria lógica.
/// `output_to_local` é uma transformação afim `[a,b,c,d,e,f]` já invertida pela
/// Web Platform (`DOMMatrix.inverse()`): local=(a*x+c*y+e, b*x+d*y+f).
#[derive(Clone, Debug, PartialEq)]
pub struct SurfacePlacement {
    pub window_id: String,
    pub visual_only: bool,
    pub frame_id: u64,
    pub output_to_local: [f64; 6],
}

#[derive(Clone, Debug, PartialEq)]
pub enum PointerRoute {
    WebView {
        output: OutputPoint,
    },
    Client {
        window_id: String,
        local: OutputPoint,
        /// Offset exigido pelo Smithay: local = output - focus_offset.
        focus_offset: OutputPoint,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyModifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub logo: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Shortcut {
    /// Código evdev, sem o deslocamento de 8 do XKB.
    pub key: u32,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub logo: bool,
}

impl Shortcut {
    pub const fn new(key: u32, modifiers: KeyModifiers) -> Self {
        Self {
            key,
            ctrl: modifiers.ctrl,
            alt: modifiers.alt,
            shift: modifiers.shift,
            logo: modifiers.logo,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlobalAction {
    QuitShell,
    RestartShell,
    ShowEmergencyUi,
    Workspace(u8),
    /// Solicita troca de VT (ex.: Ctrl+Alt+F2). O compositor deve cooperar
    /// com libseat/logind para liberar o DRM master e pausar a renderização.
    VTSwitch(u8),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyboardRoute {
    Global(GlobalAction),
    Client(String),
    WebView,
    Dropped,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PlacementStats {
    pub accepted: u64,
    pub visual_only_ignored: u64,
    pub stale_rejected: u64,
    pub future_rejected: u64,
    pub invalid_rejected: u64,
}

#[derive(Debug)]
pub struct InputRouter {
    windows: Vec<LogicalWindow>,
    /// Altura do chrome da web, medida pela página; a área abaixo dela é do cliente.
    titlebar_heights: HashMap<String, f64>,
    placements: HashMap<String, SurfacePlacement>,
    /// Tamanho da superfície (buffer) de cada cliente, em px, informado pelo
    /// shellkitd do import. O hit-test compara o local (espaço da superfície)
    /// contra este tamanho: o rect do layout e o buffer diferem quando o
    /// cliente não redimensiona (ex.: jogos de resolução fixa).
    surface_sizes: HashMap<String, (f64, f64)>,
    current_frame: u64,
    focused_client: Option<String>,
    webview_focused: bool,
    pressed_buttons: BTreeSet<u32>,
    pointer_grab: Option<PointerRoute>,
    shortcuts: BTreeMap<Shortcut, GlobalAction>,
    placement_stats: PlacementStats,
}

impl Default for InputRouter {
    fn default() -> Self {
        let mut router = Self {
            windows: Vec::new(),
            titlebar_heights: HashMap::new(),
            placements: HashMap::new(),
            surface_sizes: HashMap::new(),
            current_frame: 0,
            focused_client: None,
            webview_focused: true,
            pressed_buttons: BTreeSet::new(),
            pointer_grab: None,
            shortcuts: BTreeMap::new(),
            placement_stats: PlacementStats::default(),
        };
        // Emergência é fixa no Rust e não pode ser sobrescrita pela Web.
        // Ctrl+Shift+E/U em vez de Ctrl+Alt+F9/F10: a família Ctrl+Alt+F* é
        // interceptada pelo GNOME/logind como troca de VT e deixa a sessão
        // principal em tela preta no modo aninhado (decisão humana 2026-12-08).
        router.shortcuts.insert(
            Shortcut::new(
                16, // Q
                KeyModifiers {
                    ctrl: true,
                    shift: true,
                    ..KeyModifiers::default()
                },
            ),
            GlobalAction::QuitShell,
        );
        router.shortcuts.insert(
            Shortcut::new(
                18, // E
                KeyModifiers {
                    ctrl: true,
                    shift: true,
                    ..KeyModifiers::default()
                },
            ),
            GlobalAction::RestartShell,
        );
        router.shortcuts.insert(
            Shortcut::new(
                22, // U
                KeyModifiers {
                    ctrl: true,
                    shift: true,
                    ..KeyModifiers::default()
                },
            ),
            GlobalAction::ShowEmergencyUi,
        );
        // VT switching: Ctrl+Alt+F1..F7 (evdev 59..65).
        // Nota: no kernel/logind, Ctrl+Alt+F* troca VT diretamente.
        // Estes atalhos servem para o compositor cooperar (pausar, liberar DRM master)
        // quando a troca ocorre via libseat. Em modo aninhado (winit), não têm efeito.
        for vt in 1..=7u8 {
            let key = 58 + vt as u32; // F1=59, F2=60, ...
            router.shortcuts.insert(
                Shortcut::new(
                    key,
                    KeyModifiers {
                        ctrl: true,
                        alt: true,
                        ..KeyModifiers::default()
                    },
                ),
                GlobalAction::VTSwitch(vt),
            );
        }
        router
    }
}

impl InputRouter {
    /// Adiciona atalhos à tabela compilada no Rust. Chamadas JS não participam
    /// desta decisão; atalhos de emergência são imutáveis.
    pub fn compile_shortcuts(
        &mut self,
        bindings: &[(Shortcut, GlobalAction)],
    ) -> Result<(), String> {
        let mut candidate = self.shortcuts.clone();
        for (shortcut, action) in bindings {
            if matches!(
                self.shortcuts.get(shortcut),
                Some(
                    GlobalAction::QuitShell
                        | GlobalAction::RestartShell
                        | GlobalAction::ShowEmergencyUi,
                )
            ) {
                return Err("atalho de emergência é fixo no Rust".to_string());
            }
            if candidate.insert(*shortcut, *action).is_some() {
                return Err(format!("atalho duplicado: {shortcut:?}"));
            }
        }
        self.shortcuts = candidate;
        Ok(())
    }

    pub fn set_windows(&mut self, mut windows: Vec<LogicalWindow>) {
        windows.retain(|window| window.rect.is_valid());
        windows.sort_by_key(|a| std::cmp::Reverse(a.z_index));
        self.windows = windows;
        self.surface_sizes
            .retain(|id, _| self.windows.iter().any(|window| &window.id == id));
        if self
            .focused_client
            .as_ref()
            .is_some_and(|id| !self.windows.iter().any(|window| &window.id == id))
        {
            self.focused_client = None;
            self.webview_focused = true;
        }
    }

    /// A web mede a titlebar; o Rust não fixa altura.
    /// Essa área fica no WebView; o restante da geometria lógica vai ao cliente.
    pub fn set_titlebar_height(&mut self, id: &str, height: f64) -> Result<(), String> {
        if !height.is_finite() || height < 0.0 {
            return Err("altura de chrome inválida".to_string());
        }
        self.titlebar_heights.insert(id.to_string(), height);
        Ok(())
    }

    pub fn clear_titlebar_height(&mut self, id: &str) {
        self.titlebar_heights.remove(id);
    }

    /// Tamanho da superfície (buffer) do cliente, do import do compositor.
    /// Define o espaço que o hit-test considera "dentro do cliente".
    pub fn set_surface_size(&mut self, id: &str, width: f64, height: f64) -> Result<(), String> {
        if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
            return Err("tamanho de superfície inválido".to_string());
        }
        if !self.windows.iter().any(|window| window.id == id) {
            return Err("janela desconhecida".to_string());
        }
        self.surface_sizes.insert(id.to_string(), (width, height));
        Ok(())
    }

    pub fn set_geometry(&mut self, id: &str, rect: LogicalRect) -> Result<(), String> {
        if !rect.is_valid() {
            return Err("geometria lógica inválida".to_string());
        }
        let window = self
            .windows
            .iter_mut()
            .find(|window| window.id == id)
            .ok_or_else(|| format!("janela desconhecida: {id}"))?;
        window.rect = rect;
        Ok(())
    }

    /// Política executada após o comando tipado `windows.focus` da Web.
    pub fn focus_client(&mut self, id: &str) -> Result<(), String> {
        if !self.windows.iter().any(|window| window.id == id) {
            return Err(format!("janela desconhecida: {id}"));
        }
        self.focused_client = Some(id.to_string());
        self.webview_focused = false;
        Ok(())
    }

    pub fn focus_webview(&mut self) {
        self.focused_client = None;
        self.webview_focused = true;
    }

    pub fn focused_client(&self) -> Option<&str> {
        self.focused_client.as_deref()
    }

    pub fn begin_frame(&mut self, frame_id: u64) {
        self.current_frame = frame_id;
        self.placements
            .retain(|_, placement| placement.frame_id.saturating_add(2) >= frame_id);
    }

    pub fn current_frame(&self) -> u64 {
        self.current_frame
    }

    /// Entrada exclusiva do canal `surface_placements`. Não existe setter de
    /// matriz CSS nem outro caminho para alterar o hit-test transformado.
    pub fn surface_placements(&mut self, placement: SurfacePlacement) -> Result<(), String> {
        if placement.visual_only {
            self.placement_stats.visual_only_ignored += 1;
            return Err("visualOnly:true nunca altera o hit-test".to_string());
        }
        if placement.frame_id.saturating_add(2) < self.current_frame {
            self.placement_stats.stale_rejected += 1;
            return Err("placement mais de dois frames atrasado".to_string());
        }
        if placement.frame_id > self.current_frame {
            self.placement_stats.future_rejected += 1;
            return Err("placement de frame futuro ainda não está ativo".to_string());
        }
        if !self
            .windows
            .iter()
            .any(|window| window.id == placement.window_id)
            || !placement.output_to_local.iter().all(|v| v.is_finite())
        {
            self.placement_stats.invalid_rejected += 1;
            return Err("placement inválido ou janela desconhecida".to_string());
        }
        self.placements
            .insert(placement.window_id.clone(), placement);
        self.placement_stats.accepted += 1;
        Ok(())
    }

    pub fn placement_stats(&self) -> PlacementStats {
        self.placement_stats
    }

    /// Local do ponteiro no espaço da superfície do cliente, sem rejeitar
    /// pontos fora (o grab pode sair da superfície, semântica Wayland).
    ///
    /// Com placement, a matriz invertida da web manda (único caminho para o
    /// hit-test transformado); sem placement, a geometria do modelo com a
    /// escala superfície/área do cliente — o buffer é desenhado na área abaixo
    /// do chrome e um cliente que não redimensiona (buffer ≠ área) recebe o
    /// local no espaço que ele realmente renderiza.
    fn client_local_unclamped(&self, window: &LogicalWindow, output: OutputPoint) -> OutputPoint {
        let chrome = self
            .titlebar_heights
            .get(&window.id)
            .copied()
            .unwrap_or(0.0);
        if let Some(placement) = self.placements.get(&window.id) {
            debug_assert!(!placement.visual_only);
            debug_assert!(placement.frame_id + 2 >= self.current_frame);
            let m = placement.output_to_local;
            return OutputPoint::new(
                m[0] * output.x + m[2] * output.y + m[4],
                m[1] * output.x + m[3] * output.y + m[5],
            );
        }
        let area_w = window.rect.width;
        let area_h = (window.rect.height - chrome).max(1.0);
        let (surface_w, surface_h) = self
            .surface_sizes
            .get(&window.id)
            .copied()
            .unwrap_or((area_w, area_h));
        OutputPoint::new(
            (output.x - window.rect.x) * surface_w / area_w,
            (output.y - window.rect.y - chrome) * surface_h / area_h,
        )
    }

    /// `local` cai dentro da superfície — tamanho real do buffer; sem dado de
    /// import, a área do cliente (semântica anterior, clientes redimensionados).
    fn local_on_surface(
        &self,
        id: &str,
        local: OutputPoint,
        fallback_area: (f64, f64),
    ) -> Option<OutputPoint> {
        let (width, height) = self.surface_sizes.get(id).copied().unwrap_or(fallback_area);
        (local.x >= 0.0 && local.y >= 0.0 && local.x < width && local.y < height).then_some(local)
    }

    /// Rota de um ponto para a área do cliente de `window`; `None` quando o
    /// ponto está fora da superfície (titlebar, borda ou outra janela).
    fn client_local(&self, window: &LogicalWindow, output: OutputPoint) -> Option<OutputPoint> {
        let chrome = self
            .titlebar_heights
            .get(&window.id)
            .copied()
            .unwrap_or(0.0);
        if !self.placements.contains_key(&window.id)
            && (!window.rect.contains(output) || output.y < window.rect.y + chrome)
        {
            return None;
        }
        let local = self.client_local_unclamped(window, output);
        let fallback_area = (window.rect.width, (window.rect.height - chrome).max(1.0));
        self.local_on_surface(&window.id, local, fallback_area)
    }

    fn hit_test(&self, output: OutputPoint) -> PointerRoute {
        for window in &self.windows {
            // Sem placement, a faixa do chrome é da web (decisão imediata;
            // janelas abaixo não herdam o ponto).
            if !self.placements.contains_key(&window.id) {
                let chrome = self
                    .titlebar_heights
                    .get(&window.id)
                    .copied()
                    .unwrap_or(0.0);
                if window.rect.contains(output) && output.y < window.rect.y + chrome {
                    return PointerRoute::WebView { output };
                }
            }
            let Some(local) = self.client_local(window, output) else {
                continue;
            };
            return PointerRoute::Client {
                window_id: window.id.clone(),
                local,
                focus_offset: OutputPoint::new(output.x - local.x, output.y - local.y),
            };
        }
        PointerRoute::WebView { output }
    }

    pub fn pointer_motion(&mut self, output: OutputPoint) -> PointerRoute {
        if let Some(route) = self.pointer_grab.clone() {
            return self.route_to_grabbed(route, output);
        }
        self.hit_test(output)
    }

    /// Roteamento por hit-test ignorando o grab implícito do router. Usado
    /// enquanto um DnD grab Smithay está ativo: o alvo pode ser outra janela.
    pub fn pointer_motion_hit(&mut self, output: OutputPoint) -> PointerRoute {
        self.hit_test(output)
    }

    pub fn pointer_button(
        &mut self,
        output: OutputPoint,
        button: u32,
        pressed: bool,
    ) -> PointerRoute {
        let route = if pressed {
            self.hit_test(output)
        } else {
            self.pointer_grab
                .clone()
                .map(|route| self.route_to_grabbed(route, output))
                .unwrap_or_else(|| self.hit_test(output))
        };
        if pressed {
            self.pressed_buttons.insert(button);
            self.pointer_grab = Some(route.clone());
        } else {
            self.pressed_buttons.remove(&button);
            if self.pressed_buttons.is_empty() {
                self.pointer_grab = None;
            }
        }
        route
    }

    /// Transfere um press já existente para o grab interativo do shellkitd.
    /// Os botões físicos continuam registrados até o release; apenas o alvo do
    /// grab implícito é removido, sem sintetizar eventos para o cliente.
    pub fn clear_pointer_grab(&mut self) {
        self.pointer_grab = None;
    }

    fn route_to_grabbed(&self, route: PointerRoute, output: OutputPoint) -> PointerRoute {
        match route {
            PointerRoute::WebView { .. } => PointerRoute::WebView { output },
            PointerRoute::Client { window_id, .. } => {
                // Durante o grab o alvo não muda, mas as coordenadas continuam
                // acompanhando a geometria/placement atual daquela mesma janela
                // (sem rejeição de bounds: o grab pode sair da superfície).
                match self.hit_test(output) {
                    PointerRoute::Client {
                        window_id: hit_id,
                        local,
                        focus_offset,
                    } if hit_id == window_id => PointerRoute::Client {
                        window_id,
                        local,
                        focus_offset,
                    },
                    _ => {
                        if let Some(window) = self.windows.iter().find(|w| w.id == window_id) {
                            let local = self.client_local_unclamped(window, output);
                            PointerRoute::Client {
                                window_id,
                                local,
                                focus_offset: OutputPoint::new(
                                    output.x - local.x,
                                    output.y - local.y,
                                ),
                            }
                        } else {
                            PointerRoute::WebView { output }
                        }
                    }
                }
            }
        }
    }

    /// Decisão síncrona e exclusivamente Rust. Um acorde ausente da tabela
    /// segue para o foco atual; nenhum callback JS é aguardado.
    pub fn keyboard(&self, key: u32, modifiers: KeyModifiers) -> KeyboardRoute {
        if let Some(action) = self.shortcuts.get(&Shortcut::new(key, modifiers)).copied() {
            return KeyboardRoute::Global(action);
        }
        if let Some(id) = &self.focused_client {
            KeyboardRoute::Client(id.clone())
        } else if self.webview_focused {
            KeyboardRoute::WebView
        } else {
            KeyboardRoute::Dropped
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn router() -> InputRouter {
        let mut router = InputRouter::default();
        router.set_windows(vec![LogicalWindow {
            id: "client".into(),
            rect: LogicalRect::new(40.0, 60.0, 480.0, 320.0),
            z_index: 1,
        }]);
        router
    }

    #[test]
    fn geometria_logica_cobre_cantos_e_centro_sem_transform() {
        let mut router = router();
        for (output, expected) in [
            (OutputPoint::new(40.0, 60.0), OutputPoint::new(0.0, 0.0)),
            (
                OutputPoint::new(280.0, 220.0),
                OutputPoint::new(240.0, 160.0),
            ),
            (
                OutputPoint::new(519.999, 379.999),
                OutputPoint::new(479.999, 319.999),
            ),
        ] {
            let PointerRoute::Client { local, .. } = router.pointer_motion(output) else {
                panic!("cliente deveria receber o ponto")
            };
            assert!((local.x - expected.x).abs() <= 0.001);
            assert!((local.y - expected.y).abs() <= 0.001);
        }
        assert_eq!(
            router.pointer_motion(OutputPoint::new(520.0, 380.0)),
            PointerRoute::WebView {
                output: OutputPoint::new(520.0, 380.0)
            }
        );
    }

    #[test]
    fn visual_only_e_frames_errados_nao_alteram_hit_test() {
        let mut router = router();
        router.begin_frame(10);
        let translated = SurfacePlacement {
            window_id: "client".into(),
            visual_only: false,
            frame_id: 10,
            output_to_local: [1.0, 0.0, 0.0, 1.0, -140.0, -60.0],
        };
        let mut visual = translated.clone();
        visual.visual_only = true;
        assert!(router.surface_placements(visual).is_err());
        let mut stale = translated.clone();
        stale.frame_id = 7;
        assert!(router.surface_placements(stale).is_err());
        let mut future = translated.clone();
        future.frame_id = 11;
        assert!(router.surface_placements(future).is_err());
        assert!(matches!(
            router.pointer_motion(OutputPoint::new(550.0, 70.0)),
            PointerRoute::WebView { .. }
        ));
        assert_eq!(router.placement_stats().accepted, 0);
    }

    #[test]
    fn opt_in_aplica_mapa_ja_invertido_e_frame_seguinte_expira() {
        let mut router = router();
        router.begin_frame(10);
        router
            .surface_placements(SurfacePlacement {
                window_id: "client".into(),
                visual_only: false,
                frame_id: 10,
                output_to_local: [0.5, 0.0, 0.0, 0.5, -140.0, -60.0],
            })
            .unwrap();
        let PointerRoute::Client { local, .. } =
            router.pointer_motion(OutputPoint::new(520.0, 360.0))
        else {
            panic!("placement deveria rotear ao cliente")
        };
        assert_eq!(local, OutputPoint::new(120.0, 120.0));
        router.begin_frame(11);
        assert!(matches!(
            router.pointer_motion(OutputPoint::new(520.0, 360.0)),
            PointerRoute::Client { .. }
        ));
        router.begin_frame(13);
        assert!(matches!(
            router.pointer_motion(OutputPoint::new(520.0, 360.0)),
            PointerRoute::WebView { .. }
        ));
    }

    #[test]
    fn titlebar_medida_pela_web_fica_no_webview() {
        let mut router = router();
        router
            .set_titlebar_height("client", 24.0)
            .expect("altura válida");
        assert!(matches!(
            router.pointer_motion(OutputPoint::new(100.0, 70.0)),
            PointerRoute::WebView { .. }
        ));
        assert!(matches!(
            router.pointer_motion(OutputPoint::new(100.0, 100.0)),
            PointerRoute::Client { .. }
        ));
    }

    #[test]
    fn grab_implicito_preserva_cliente_ate_soltar() {
        let mut router = router();
        let inside = OutputPoint::new(100.0, 100.0);
        assert!(matches!(
            router.pointer_button(inside, 0x110, true),
            PointerRoute::Client { .. }
        ));
        let PointerRoute::Client {
            window_id, local, ..
        } = router.pointer_motion(OutputPoint::new(700.0, 500.0))
        else {
            panic!("drag escapou do cliente")
        };
        assert_eq!(window_id, "client");
        assert_eq!(local, OutputPoint::new(660.0, 440.0));
        router.pointer_button(OutputPoint::new(700.0, 500.0), 0x110, false);
        assert!(matches!(
            router.pointer_motion(OutputPoint::new(700.0, 500.0)),
            PointerRoute::WebView { .. }
        ));
    }

    #[test]
    fn foco_e_tabela_de_atalhos_sao_sincronos() {
        let mut router = router();
        router
            .compile_shortcuts(&[(
                Shortcut::new(
                    16, // Q
                    KeyModifiers {
                        ctrl: true,
                        alt: true,
                        ..KeyModifiers::default()
                    },
                ),
                GlobalAction::Workspace(2),
            )])
            .unwrap();
        let modifiers = KeyModifiers {
            ctrl: true,
            alt: true,
            ..KeyModifiers::default()
        };
        assert_eq!(
            router.keyboard(16, modifiers),
            KeyboardRoute::Global(GlobalAction::Workspace(2))
        );
        router.focus_client("client").unwrap();
        assert_eq!(
            router.keyboard(30, KeyModifiers::default()),
            KeyboardRoute::Client("client".into())
        );
        router.focus_webview();
        assert_eq!(
            router.keyboard(30, KeyModifiers::default()),
            KeyboardRoute::WebView
        );
        // Emergência (Ctrl+Shift+E) é fixa no Rust: a web não pode sobrescrevê-la.
        let emergency = KeyModifiers {
            ctrl: true,
            shift: true,
            ..KeyModifiers::default()
        };
        assert_eq!(
            router.keyboard(16, emergency),
            KeyboardRoute::Global(GlobalAction::QuitShell)
        );
        assert_eq!(
            router.keyboard(18, emergency),
            KeyboardRoute::Global(GlobalAction::RestartShell)
        );
        assert!(router
            .compile_shortcuts(&[(Shortcut::new(18, emergency), GlobalAction::Workspace(1),)])
            .is_err());
    }

    #[test]
    fn tamanho_de_superficie_invalido_ou_janela_desconhecida_e_rejeitado() {
        let mut router = router();
        assert!(router.set_surface_size("client", 0.0, 100.0).is_err());
        assert!(router.set_surface_size("client", f64::NAN, 100.0).is_err());
        assert!(router.set_surface_size("outra", 100.0, 100.0).is_err());
        assert!(router.set_surface_size("client", 100.0, 100.0).is_ok());
        router.set_windows(vec![]);
        assert!(router.surface_sizes.is_empty());
    }

    #[test]
    fn superficie_igual_a_area_mantem_o_comportamento_anterior() {
        let mut router = router();
        router.set_surface_size("client", 480.0, 320.0).unwrap();
        let PointerRoute::Client {
            local,
            focus_offset,
            ..
        } = router.pointer_motion(OutputPoint::new(280.0, 220.0))
        else {
            panic!("o centro do cliente deve rotear ao cliente");
        };
        assert_eq!(local, OutputPoint::new(240.0, 160.0));
        assert_eq!(focus_offset, OutputPoint::new(40.0, 60.0));
    }

    #[test]
    fn cliente_que_nao_redimensiona_recebe_local_escalado() {
        let mut router = router();
        router.set_surface_size("client", 1280.0, 640.0).unwrap();
        let PointerRoute::Client { local, .. } =
            router.pointer_motion(OutputPoint::new(280.0, 220.0))
        else {
            panic!("o centro do cliente deve rotear ao cliente");
        };
        // Área 480x320 → superfície 1280x640: escala 2 na direção de cada eixo.
        assert_eq!(local, OutputPoint::new(640.0, 320.0));
        // Origem do buffer no topo-esquerdo da área do cliente.
        let PointerRoute::Client { local, .. } =
            router.pointer_motion(OutputPoint::new(40.0, 60.0))
        else {
            panic!("o topo-esquerdo da área deve rotear ao cliente");
        };
        assert_eq!(local, OutputPoint::new(0.0, 0.0));
    }

    #[test]
    fn titlebar_da_web_e_fora_do_rect_nao_vao_ao_cliente_escalado() {
        let mut router = router();
        router.set_titlebar_height("client", 30.0).unwrap();
        router.set_surface_size("client", 1280.0, 580.0).unwrap();
        // y=70 < 60+30: faixa do chrome é da web.
        assert!(matches!(
            router.pointer_motion(OutputPoint::new(100.0, 70.0)),
            PointerRoute::WebView { .. }
        ));
        // Fora do rect.
        assert!(matches!(
            router.pointer_motion(OutputPoint::new(30.0, 200.0)),
            PointerRoute::WebView { .. }
        ));
        let PointerRoute::Client { local, .. } =
            router.pointer_motion(OutputPoint::new(40.0, 90.0))
        else {
            panic!("o topo da área do cliente deve rotear ao cliente");
        };
        assert_eq!(local, OutputPoint::new(0.0, 0.0));
    }

    #[test]
    fn placement_escalado_bate_pelo_tamanho_da_superficie() {
        let mut router = router();
        router.begin_frame(5);
        router.set_surface_size("client", 1280.0, 640.0).unwrap();
        // A web mapeia a superfície 1280x640 no rect (40,60,480,320).
        let sx = 1280.0 / 480.0;
        let sy = 640.0 / 320.0;
        router
            .surface_placements(SurfacePlacement {
                window_id: "client".into(),
                visual_only: false,
                frame_id: 5,
                output_to_local: [sx, 0.0, 0.0, sy, -40.0 * sx, -60.0 * sy],
            })
            .unwrap();
        let PointerRoute::Client { local, .. } =
            router.pointer_motion(OutputPoint::new(280.0, 220.0))
        else {
            panic!("o centro deve rotear ao cliente");
        };
        assert_eq!(local, OutputPoint::new(640.0, 320.0));
        // Ponto que a matriz leva fora da superfície (acima do elemento) é
        // da web, não do cliente.
        assert!(matches!(
            router.pointer_motion(OutputPoint::new(100.0, 20.0)),
            PointerRoute::WebView { .. }
        ));
    }
}
