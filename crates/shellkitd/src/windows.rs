//! Modelo de janelas autoritativo do shellkitd (SPEC 4.3/5.2).
//!
//! Puro e testável sem GPU: geometria lógica, foco exclusivo, minimizar/
//! maximizar, stacking (`z`) e o snapshot JSON que a web recebe. O Rust é o
//! dono; a web só recebe snapshot/patches e envia comandos tipados.
//!
//! O vínculo superfície Wayland ↔ id é do `main` (este módulo não conhece
//! Smithay). Janelas minimizadas saem do hit-test (`logical_windows`).

use std::collections::BTreeMap;

use shellkit_protocol::domain::{WindowGeometry, WindowSnapshot};
use shellkit_web::input_router::{LogicalRect, LogicalWindow};

#[derive(Clone, Debug)]
pub struct Window {
    pub id: String,
    pub title: Option<String>,
    pub app_id: Option<String>,
    pub rect: LogicalRect,
    pub focused: bool,
    pub minimized: bool,
    pub maximized: bool,
    pub z: u64,
    pre_maximize: Option<LogicalRect>,
}

impl Window {
    /// Forma do contrato (SDK-DX v2 §3B), gerada do `shellkit-protocol`.
    /// P1: workspace único e saída única; urgência/pid/ícone chegam com M4/M5.
    pub fn to_snapshot(&self) -> WindowSnapshot {
        WindowSnapshot {
            id: self.id.clone(),
            title: self.title.clone(),
            app_id: self.app_id.clone(),
            workspace: "current".to_string(),
            output: "nested-0".to_string(),
            geometry: WindowGeometry {
                x: self.rect.x,
                y: self.rect.y,
                width: self.rect.width,
                height: self.rect.height,
            },
            focused: self.focused,
            minimized: self.minimized,
            maximized: self.maximized,
            fullscreen: false,
            urgency: false,
            pid: None,
            icon: None,
            z: self.z,
        }
    }
}

pub struct WindowModel {
    windows: Vec<Window>,
    next_id: u64,
    next_z: u64,
    output_size: (f64, f64),
    /// Saídas ativas (extend). Vazio = mesa única `output_size` na origem.
    outputs: Vec<LogicalRect>,
}

impl WindowModel {
    pub fn new(output_size: (f64, f64)) -> Self {
        Self {
            windows: Vec::new(),
            next_id: 1,
            next_z: 1,
            output_size,
            outputs: Vec::new(),
        }
    }

    /// Retângulos das saídas físicas ativas (geometria autoritativa, SPEC 5.2).
    /// O maximize usa a saída que contém o centro da janela.
    pub fn set_outputs(&mut self, outputs: Vec<LogicalRect>) {
        self.outputs = outputs;
    }

    /// Janela nova com geometria padrão em cascata. O configure autoritativo
    /// ao cliente é aplicado pelo main com este rect.
    pub fn add(&mut self) -> String {
        let id = format!("w{}", self.next_id);
        self.next_id += 1;
        let n = self.windows.len() as f64;
        let offset = 40.0 + 30.0 * (n % 8.0);
        let width = 480.0_f64.min(self.output_size.0 - offset - 20.0).max(160.0);
        let height = 320.0_f64.min(self.output_size.1 - offset - 20.0).max(120.0);
        let z = self.next_z;
        self.next_z += 1;
        self.windows.push(Window {
            id: id.clone(),
            title: None,
            app_id: None,
            rect: LogicalRect::new(offset, offset, width, height),
            focused: false,
            minimized: false,
            maximized: false,
            z,
            pre_maximize: None,
        });
        id
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.windows.len();
        self.windows.retain(|w| w.id != id);
        self.windows.len() != before
    }

    pub fn get(&self, id: &str) -> Option<&Window> {
        self.windows.iter().find(|w| w.id == id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut Window> {
        self.windows.iter_mut().find(|w| w.id == id)
    }

    pub fn ids(&self) -> Vec<String> {
        self.windows.iter().map(|w| w.id.clone()).collect()
    }

    pub fn set_title(&mut self, id: &str, title: Option<String>) -> bool {
        match self.get_mut(id) {
            Some(w) => {
                w.title = title;
                true
            }
            None => false,
        }
    }

    pub fn set_app_id(&mut self, id: &str, app_id: Option<String>) -> bool {
        match self.get_mut(id) {
            Some(w) => {
                w.app_id = app_id;
                true
            }
            None => false,
        }
    }

    /// Geometria autoritativa (SPEC 5.2): mover/redimensionar uma janela
    /// maximizada a restaura primeiro.
    pub fn set_geometry(&mut self, id: &str, rect: LogicalRect) -> bool {
        match self.get_mut(id) {
            Some(w) => {
                w.rect = rect;
                w.maximized = false;
                w.pre_maximize = None;
                true
            }
            None => false,
        }
    }

    /// Foco exclusivo; `None` = foco no WebView do shell.
    pub fn focus(&mut self, id: Option<&str>) -> bool {
        if let Some(id) = id {
            if !self.windows.iter().any(|w| w.id == id) {
                return false;
            }
        }
        for w in &mut self.windows {
            w.focused = Some(w.id.as_str()) == id;
        }
        true
    }

    pub fn focused(&self) -> Option<&str> {
        self.windows
            .iter()
            .find(|w| w.focused)
            .map(|w| w.id.as_str())
    }

    /// Minimizar esconde a janela na cena (xdg não tem estado "minimized";
    /// o configure envia `Suspended`). Quem estava focado perde o foco.
    pub fn set_minimized(&mut self, id: &str, minimized: bool) -> bool {
        match self.get_mut(id) {
            Some(w) => {
                w.minimized = minimized;
                if minimized {
                    w.focused = false;
                }
                true
            }
            None => false,
        }
    }

    pub fn set_maximized(&mut self, id: &str, maximized: bool) -> bool {
        let Some(window_rect) = self.get(id).map(|w| w.rect) else {
            return false;
        };
        let target = self.maximize_target(&window_rect);
        match self.get_mut(id) {
            Some(w) => {
                if maximized && !w.maximized {
                    w.pre_maximize = Some(w.rect);
                    w.rect = target;
                } else if !maximized && w.maximized {
                    if let Some(rect) = w.pre_maximize.take() {
                        w.rect = rect;
                    }
                }
                w.maximized = maximized;
                true
            }
            None => false,
        }
    }

    /// Saída alvo do maximize: a que contém o centro da janela; fora de todas
    /// (ou sem saídas registradas), a mesa inteira (comportamento anterior).
    fn maximize_target(&self, window_rect: &LogicalRect) -> LogicalRect {
        if !self.outputs.is_empty() {
            let cx = window_rect.x + window_rect.width / 2.0;
            let cy = window_rect.y + window_rect.height / 2.0;
            if let Some(output) = self
                .outputs
                .iter()
                .find(|r| cx >= r.x && cx < r.x + r.width && cy >= r.y && cy < r.y + r.height)
            {
                return *output;
            }
        }
        LogicalRect::new(0.0, 0.0, self.output_size.0, self.output_size.1)
    }

    /// Stacking: maior `z` recebe o hit-test primeiro e a UI ordena por ele.
    pub fn raise(&mut self, id: &str) -> bool {
        let z = self.next_z;
        match self.get_mut(id) {
            Some(w) => {
                w.z = z;
                self.next_z += 1;
                true
            }
            None => false,
        }
    }

    /// Janelas visíveis para o hit-test (minimizadas ficam fora).
    pub fn logical_windows(&self) -> Vec<LogicalWindow> {
        self.windows
            .iter()
            .filter(|w| !w.minimized)
            .map(|w| LogicalWindow {
                id: w.id.clone(),
                rect: w.rect,
                z_index: w.z as i32,
            })
            .collect()
    }

    pub fn windows_map(&self) -> BTreeMap<String, WindowSnapshot> {
        self.windows
            .iter()
            .map(|w| (w.id.clone(), w.to_snapshot()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foco_e_exclusivo_e_none_foca_a_web() {
        let mut model = WindowModel::new((1280.0, 800.0));
        let a = model.add();
        let b = model.add();
        assert!(model.focus(Some(&a)));
        assert_eq!(model.focused(), Some(a.as_str()));
        assert!(model.focus(Some(&b)));
        assert_eq!(model.focused(), Some(b.as_str()));
        assert!(!model.get(&a).unwrap().focused);
        assert!(model.focus(None));
        assert_eq!(model.focused(), None);
        assert!(!model.focus(Some("inexistente")));
    }

    #[test]
    fn minimizar_tira_do_hit_test_e_derruba_o_foco() {
        let mut model = WindowModel::new((1280.0, 800.0));
        let a = model.add();
        model.focus(Some(&a));
        assert!(model.set_minimized(&a, true));
        assert!(model.logical_windows().is_empty());
        assert_eq!(model.focused(), None);
        assert!(model.set_minimized(&a, false));
        assert_eq!(model.logical_windows().len(), 1);
    }

    #[test]
    fn maximizar_ocupa_a_saida_e_restaurar_volta_a_geometria() {
        let mut model = WindowModel::new((1280.0, 800.0));
        let a = model.add();
        let original = model.get(&a).unwrap().rect;
        assert!(model.set_maximized(&a, true));
        assert_eq!(
            model.get(&a).unwrap().rect,
            LogicalRect::new(0.0, 0.0, 1280.0, 800.0)
        );
        assert!(model.set_maximized(&a, false));
        assert_eq!(model.get(&a).unwrap().rect, original);
        // set_geometry numa maximizada restaura antes de aplicar.
        model.set_maximized(&a, true);
        let rect = LogicalRect::new(10.0, 20.0, 300.0, 200.0);
        assert!(model.set_geometry(&a, rect));
        assert!(!model.get(&a).unwrap().maximized);
        assert_eq!(model.get(&a).unwrap().rect, rect);
    }

    #[test]
    fn maximizar_ocupa_apenas_a_saida_da_janela() {
        let mut model = WindowModel::new((3840.0, 1080.0));
        model.set_outputs(vec![
            LogicalRect::new(0.0, 0.0, 1920.0, 1080.0),
            LogicalRect::new(1920.0, 0.0, 1920.0, 1080.0),
        ]);
        let a = model.add();
        let no_segundo = LogicalRect::new(2200.0, 100.0, 480.0, 320.0);
        model.set_geometry(&a, no_segundo);
        assert!(model.set_maximized(&a, true));
        assert_eq!(
            model.get(&a).unwrap().rect,
            LogicalRect::new(1920.0, 0.0, 1920.0, 1080.0)
        );
        assert!(model.set_maximized(&a, false));
        assert_eq!(model.get(&a).unwrap().rect, no_segundo);

        // Janela no primeiro monitor maximiza no primeiro.
        let b = model.add();
        model.set_geometry(&b, LogicalRect::new(100.0, 50.0, 480.0, 320.0));
        assert!(model.set_maximized(&b, true));
        assert_eq!(
            model.get(&b).unwrap().rect,
            LogicalRect::new(0.0, 0.0, 1920.0, 1080.0)
        );
    }

    #[test]
    fn raise_aumenta_z_e_snapshot_tem_forma_do_store() {
        let mut model = WindowModel::new((1280.0, 800.0));
        let a = model.add();
        let b = model.add();
        let z_b_before = model.get(&b).unwrap().z;
        assert!(model.raise(&a));
        assert!(model.get(&a).unwrap().z > z_b_before);
        let logical = model.logical_windows();
        assert_eq!(logical[0].z_index, model.get(&a).unwrap().z as i32);
        let snap = serde_json::to_value(model.windows_map()).expect("snapshot serializável");
        assert!(snap[&a]["geometry"]["width"].is_number());
        assert!(snap[&b]["focused"].is_boolean());
        assert_eq!(snap[&a]["appId"], serde_json::json!(null));
        assert_eq!(snap[&a]["workspace"], "current");
        assert!(model.remove(&a));
        assert!(!model.windows_map().contains_key(&a));
    }
}
