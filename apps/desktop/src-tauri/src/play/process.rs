use std::path::Path;

pub(super) fn start_game_process(executable: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let directory = executable
            .parent()
            .ok_or("El ejecutable no tiene carpeta")?;
        let mut child = std::process::Command::new(executable)
            .current_dir(directory)
            .spawn()
            .map_err(|error| format!("No se pudo iniciar el juego: {error}"))?;
        crate::play::game_exit::watch(child.id(), directory);
        let _ = std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err(format!(
            "Lanzamiento directo con Proton/Wine pendiente de configurar para {}. No se abrirá el launcher de la colección.",
            executable.display()
        ))
    }
}
