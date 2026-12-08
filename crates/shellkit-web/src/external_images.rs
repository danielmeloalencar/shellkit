//! Provider de imagens externas do embedder (rota A, ADR-0001; extraído do
//! harness G3/S6 para o produto no P1).
//!
//! Cada canvas `data-shellkit-external-image` registra um `ExternalImageId`;
//! cada commit do cliente publica uma **geração** com id próprio, para que uma
//! display list antiga continue amostrando a textura antiga enquanto o update
//! novo está retido pelo gate de época do Servo (invariante 5.3, SPEC).
//!
//! Ciclo de vida do buffer (invariante 5.3): o `SurfaceBuffer` (clone que
//! detém o `wl_buffer`) é retido até o `unlock` do WebRender; a geração só é
//! solta quando a display list compatível foi instalada e nenhum lock ficou
//! pendente ⇒ `wl_buffer.release` só depois do último uso pelo motor.
//!
//! `unlock(seq)` ocorre dentro do `paint()` do Servo
//! (`Painter::render` → `Renderer::render`); por isso [`was_unlocked`] é a
//! prova de que a textura já contém o commit — o present do shell espera por
//! ela antes de apresentar (lição S6: commit→present ≤ 1 frame).

use std::collections::{HashMap, HashSet};
use std::io::Write;

use servo::{EmbedderExternalImageProvider, ExternalImageId, ImageKey};
use servo_base::Epoch;
use smithay::backend::renderer::gles::GlesTexture;
use smithay::backend::renderer::utils::Buffer as SurfaceBuffer;

macro_rules! log {
    ($($arg:tt)*) => {{
        println!($($arg)*);
        let _ = std::io::stdout().flush();
    }};
}

/// Estado de uma geração publicada. `buffer` é retido até o unlock; é solto
/// dentro do unlock seguinte ⇒ release só depois do último frame que usou o
/// buffer.
struct FrameImage {
    tex: GlesTexture,
    buffer: Option<SurfaceBuffer>,
    buf_size: (i32, i32),
    seq: u64,
    retire_after: u32,
    locks_pending: u64,
}

struct ImageEntry {
    label: String,
    key: ImageKey,
    id: ExternalImageId,
    buf_size: (i32, i32),
    frames: HashMap<u64, FrameImage>,
    installed_epoch: u32,
    epoch: u32,
    kind: &'static str,
    commits: u64,
    locks: u64,
    unlocks: u64,
    releases: u64,
    tex_ids_seen: HashSet<u32>,
    unlocked_sequences: HashSet<u64>,
}

/// Provider registrado no `ServoBuilder::embedder_external_image_provider`.
/// A chave de cada entrada é o id registrado pelo canvas; aliases cobrem cada
/// geração publicada.
pub struct ExternalImageProvider {
    entries: HashMap<u64, ImageEntry>,
    aliases: HashMap<u64, u64>,
}

impl ExternalImageProvider {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
            aliases: HashMap::new(),
        }
    }

    /// Publica uma geração nova para o rótulo. Cada geração tem um
    /// `ExternalImageId` próprio (display lists antigas seguem amostrando a
    /// textura antiga). Devolve o update a enviar ao Servo, ou `None` se o
    /// rótulo não está registrado.
    pub fn publish(
        &mut self,
        label: &str,
        kind: &'static str,
        tex: GlesTexture,
        buffer: Option<SurfaceBuffer>,
        buf_size: (i32, i32),
        producer_seq: u64,
        new_id: ExternalImageId,
        explicit_epoch: Option<u32>,
    ) -> Option<(
        ImageKey,
        ExternalImageId,
        Epoch,
        webrender_api::ImageDescriptor,
    )> {
        let root = self
            .entries
            .iter()
            .find(|(_, entry)| entry.label == label)
            .map(|(id, _)| *id)?;
        self.aliases.insert(new_id.0, root);
        let entry = self.entries.get_mut(&root)?;
        entry.commits += 1;
        entry.kind = kind;
        entry.tex_ids_seen.insert(tex.tex_id());
        entry.epoch = explicit_epoch.unwrap_or(entry.epoch + 1);
        let epoch = Epoch(entry.epoch);
        if let Some(previous) = entry.frames.get_mut(&entry.id.0) {
            previous.retire_after = entry.epoch;
        }
        entry.id = new_id;
        entry.buf_size = buf_size;
        entry.frames.insert(
            new_id.0,
            FrameImage {
                tex,
                buffer,
                buf_size,
                // Sequência de commits desta superfície, não o contador global
                // do compositor: chave de correlação commit→present.
                seq: producer_seq,
                retire_after: u32::MAX,
                locks_pending: 0,
            },
        );
        let descriptor = webrender_api::ImageDescriptor::new(
            buf_size.0,
            buf_size.1,
            webrender_api::ImageFormat::BGRA8,
            webrender_api::ImageDescriptorFlags::empty(),
        );
        Some((entry.key, entry.id, epoch, descriptor))
    }

    /// Display list instalada: gerações com `retire_after <= epoch` ficam
    /// elegíveis à destruição no próximo unlock.
    pub fn note_installed_epoch(&mut self, epoch: u32) {
        for entry in self.entries.values_mut() {
            entry.installed_epoch = entry.installed_epoch.max(epoch);
        }
    }

    /// Cliente desconectado: a geração atual fica elegível à destruição, mas
    /// somente o unlock correspondente solta textura e buffer.
    pub fn clear_label(&mut self, label: &str) {
        if let Some(entry) = self.entry_by_label(label) {
            if let Some(frame) = entry.frames.get_mut(&entry.id.0) {
                frame.retire_after = entry.installed_epoch;
            }
            log!("[img] clear label={label}");
        }
    }

    pub fn unlocked_sequences(&self, label: &str) -> Vec<u64> {
        self.entries
            .values()
            .find(|entry| entry.label == label)
            .map(|entry| entry.unlocked_sequences.iter().copied().collect())
            .unwrap_or_default()
    }

    /// Prova de que o WebRender já pintou a geração `seq` deste rótulo
    /// (unlock ocorre dentro do paint). O present espera por isto.
    pub fn was_unlocked(&self, label: &str, seq: u64) -> bool {
        self.entries
            .values()
            .find(|entry| entry.label == label)
            .is_some_and(|entry| entry.unlocked_sequences.contains(&seq))
    }

    /// Zera o histórico de unlocks de um rótulo (fronteira de medição), para
    /// que seqs antigos não sejam re-carimbados com um present novo.
    pub fn reset_measurement(&mut self, label: &str) {
        if let Some(entry) = self.entries.values_mut().find(|entry| entry.label == label) {
            entry.unlocked_sequences.clear();
        }
    }

    /// (commits, locks, unlocks, releases, epoch, texturas distintas, kind).
    pub fn stats(&self, label: &str) -> Option<(u64, u64, u64, u64, u32, usize, String)> {
        self.entries.values().find(|e| e.label == label).map(|e| {
            (
                e.commits,
                e.locks,
                e.unlocks,
                e.releases,
                e.epoch,
                e.tex_ids_seen.len(),
                e.kind.to_string(),
            )
        })
    }

    fn entry_by_label(&mut self, label: &str) -> Option<&mut ImageEntry> {
        self.entries.values_mut().find(|e| e.label == label)
    }
}

impl Default for ExternalImageProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl EmbedderExternalImageProvider for ExternalImageProvider {
    fn lock(&mut self, id: u64) -> Option<(u32, euclid::default::Size2D<i32>)> {
        let root = *self.aliases.get(&id)?;
        let entry = self.entries.get_mut(&root)?;
        entry.locks += 1;
        let frame = entry.frames.get_mut(&id)?;
        frame.locks_pending += 1;
        let tex_id = frame.tex.tex_id();
        let (w, h) = frame.buf_size;
        log!(
            "[img] lock label={} id={id} epoch={} tex={tex_id}",
            entry.label,
            entry.epoch,
        );
        Some((tex_id, euclid::default::Size2D::new(w, h)))
    }

    fn unlock(&mut self, id: u64) {
        let Some(root) = self.aliases.get(&id).copied() else {
            return;
        };
        let Some(entry) = self.entries.get_mut(&root) else {
            return;
        };
        entry.unlocks += 1;
        log!(
            "[img] unlock label={} id={id} epoch={} n_unlock={}",
            entry.label,
            entry.epoch,
            entry.unlocks
        );
        if let Some(frame) = entry.frames.get_mut(&id) {
            frame.locks_pending = frame.locks_pending.saturating_sub(1);
            // O unlock fecha o uso desta textura pelo WebRender. Registrar aqui
            // (e não só no release) permite correlacionar o frame apresentado
            // mesmo quando o buffer anterior ainda está aguardando retire.
            entry.unlocked_sequences.insert(frame.seq);
        }
        // Com um ID por geração, a geração antiga pode ter tido seu último
        // unlock antes do publish seguinte. Ela só é solta quando a display
        // list compatível foi instalada e nenhum lock dela ficou pendente.
        let eligible: Vec<u64> = entry
            .frames
            .iter()
            .filter(|(_, frame)| {
                frame.locks_pending == 0 && frame.retire_after <= entry.installed_epoch
            })
            .map(|(frame_id, _)| *frame_id)
            .collect();
        for retired_id in eligible {
            let Some(frame) = entry.frames.remove(&retired_id) else {
                continue;
            };
            let seq = frame.seq;
            drop(frame.tex);
            if let Some(buffer) = frame.buffer {
                entry.unlocked_sequences.insert(seq);
                drop(buffer); // o cliente confirma o wl_buffer.release real
                entry.releases += 1;
                log!(
                    "[img] release label={} seq={seq} n_release={}",
                    entry.label,
                    entry.releases
                );
            }
        }
    }

    fn registered(
        &mut self,
        id: ExternalImageId,
        key: ImageKey,
        size: servo::DeviceIntSize,
        label: &str,
    ) {
        self.aliases.insert(id.0, id.0);
        self.entries.insert(
            id.0,
            ImageEntry {
                label: label.to_string(),
                key,
                id,
                buf_size: (size.width, size.height),
                frames: HashMap::new(),
                installed_epoch: 0,
                epoch: 0,
                kind: "none",
                commits: 0,
                locks: 0,
                unlocks: 0,
                releases: 0,
                tex_ids_seen: HashSet::new(),
                unlocked_sequences: HashSet::new(),
            },
        );
        log!(
            "[img] registered id={id:?} key={key:?} {}x{} label={label}",
            size.width,
            size.height
        );
    }

    fn unregistered(&mut self, id: ExternalImageId, key: ImageKey) {
        // A entrada é mantida (com aliases) para não panificar o unlock de um
        // frame em voo; ver risco registrado no STATE (S4b/unlock após remoção).
        log!("[img] unregistered id={id:?} key={key:?}");
    }
}
