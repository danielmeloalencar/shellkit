// EXCERPT ONLY — not a complete/compilable source file.
// Origin: shellkit crates/shellkitd/src/main.rs @ 29f6ae78e1a727656b61db93386b2b28e2178b2b
// --- original lines 3252-3276 ---
    shell.metrics.begin_measurement();
    match std::env::var("SHELLKIT_SECONDS") {
        Ok(secs) => {
            let secs: u64 = secs.parse().map_err(|_| "SHELLKIT_SECONDS inválido")?;
            shell.run_for(Duration::from_secs(secs));
            log!(
                "[p1] fim scriptado frames={} janelas={} restarts={}",
                shell.frames_presented,
                shell.model.ids().len(),
                shell.restart_count
            );
        }
        Err(_) => {
            log!(
                "[p1] modo interativo: Ctrl+Shift+Q encerra (nested também aceita fechar a janela)"
            );
            while !shell.quit {
                shell.frame_once();
            }
        }
    }
    shell.metrics.log_summary();
    log!("[p1] metrics_json={}", shell.metrics.to_json());
    log!("[p1] encerrado frames={}", shell.frames_presented);
    Ok(())
