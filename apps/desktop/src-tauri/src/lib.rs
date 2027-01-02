//! Native side of the desktop. Each module offers the commands of one area of the interface.

mod catalog;
mod creator;
mod downloads;
mod github;
mod imports;
mod installations;
mod khmelonmix;
mod library;
mod links;
mod play;
mod profiles;
mod reports;
mod save_editor;
mod system;
mod tools;
mod updates;

use std::time::SystemTime;
use tauri::{Emitter as _, Manager as _};

use library::store::LibraryWrite;

pub fn run_worker_if_requested() -> bool {
    if play::game_exit::run_worker_if_requested() {
        return true;
    }
    moogle_lua_runtime::worker::run_if_requested() || imports::run_worker_if_requested()
}

/// Starts the desktop manager.
pub fn run() {
    tauri::Builder::default()
        // It has to be the first one: a second copy only gives its link to the one that is open.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            links::show_window(app);
        }))
        .plugin(tauri_plugin_deep_link::init())
        .manage(imports::Pending::default())
        .manage(imports::Jobs::default())
        .manage(LibraryWrite::default())
        .manage(links::Opened::default())
        .manage(catalog::Listing::default())
        .manage(tools::Listing::default())
        .manage(profiles::preview_cache::PreviewCache::default())
        .manage(play::Jobs::default())
        .manage(khmelonmix::Jobs::default())
        .setup(|app| {
            let started = SystemTime::now();
            links::listen(app.handle());
            // Not needed for the first screen, so it must not delay the window.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                // If it fails, the next game that is opened says why.
                let _ = play::saves::repair_or_wait(&handle);
                let _ = imports::cleanup_stale_staging(&handle, started);
                links::register(&handle);
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && updates::must_stay_open(window.app_handle())
            {
                api.prevent_close();
                // The interface says why.
                let _ = window.emit("stays-open", ());
            }
        })
        .plugin(tauri_plugin_process::init())
        .plugin(updates::plugin())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            installations::discover_installations,
            installations::validate_manual_installation,
            installations::port_setup::install_port,
            installations::port_setup::open_port_page,
            play::commands::profile_install_status,
            play::commands::profile_install_progress,
            play::commands::cancel_profile_install,
            play::commands::restore_game,
            play::launch::run_profile_launch,
            play::saves::note_steam_cloud_off,
            play::saves::open_steam_properties,
            play::saves::open_saves_folder,
            save_editor::found::find_saves,
            save_editor::open_saves,
            save_editor::save_sections,
            save_editor::change_save,
            save_editor::copy_save,
            save_editor::export_save,
            save_editor::undo_save,
            play::approved_code::commands::approved_mods,
            play::approved_code::commands::forget_approved_code,
            khmelonmix::commands::khmelonmix_status,
            khmelonmix::commands::khmelonmix_update_status,
            khmelonmix::commands::open_khmelonmix_assets_download,
            khmelonmix::commands::set_khmelonmix_rom_directory,
            khmelonmix::commands::khmelonmix_progress,
            khmelonmix::commands::cancel_khmelonmix_operation,
            khmelonmix::commands::install_khmelonmix,
            khmelonmix::commands::install_khmelonmix_assets,
            khmelonmix::commands::remove_khmelonmix,
            khmelonmix::commands::launch_khmelonmix,
            library::load_mod_library,
            library::mods_folder::mods_folder,
            library::mods_folder::open_mods_folder,
            library::mods_folder::move_mods_folder,
            library::new_versions::check_mod_versions,
            library::presentation::get_mod_presentation,
            library::presentation::open_mod_repository,
            library::presentation::get_mod_files,
            catalog::commands::mod_catalog,
            catalog::commands::mod_catalog_details,
            github::open_repository,
            links::linked_mod,
            catalog::nexus::open_nexus_mods,
            tools::commands::tool_catalog,
            tools::commands::tool_details,
            tools::commands::installed_tools,
            tools::commands::install_tool,
            tools::commands::remove_tool,
            tools::commands::open_tool,
            tools::commands::open_tool_folder,
            tools::commands::outdated_tools,
            tools::storage::tools_folder,
            tools::storage::open_tools_folder,
            tools::storage::move_tools_folder,
            imports::commands::import_mod_package,
            imports::jobs::cancel_mod_operation,
            imports::operations::validate_repository_lua,
            imports::commands::download_external_source,
            imports::commands::inspect_repository_source,
            imports::commands::inspect_legacy_archive_source,
            imports::commands::inspect_legacy_archive_url_source,
            imports::commands::inspect_local_pak_source,
            imports::commands::import_local_pak_source,
            imports::commands::import_reviewed_repository,
            imports::commands::update_mod,
            creator::review_mod_folder,
            creator::add_mod_option,
            creator::remove_mod_option,
            creator::published_mod_files,
            creator::create_release_mod,
            creator::read_mod_icon,
            creator::create_mod,
            creator::extraction::extraction_info,
            creator::extraction::extract_game,
            creator::extraction::open_files_folder,
            library::remove_mod_package,
            profiles::commands::load_profile_state,
            profiles::commands::create_profile,
            profiles::commands::rename_profile,
            profiles::commands::set_profile_installation,
            profiles::commands::set_profile_own_saves,
            profiles::commands::set_profile_folder_mod_enabled,
            profiles::folder_mods::game_folder_mods,
            profiles::commands::delete_profile,
            profiles::commands::activate_profile,
            profiles::commands::assign_profile_mod,
            profiles::commands::unassign_profile_mod,
            profiles::commands::set_profile_mod_enabled,
            profiles::commands::set_profile_mod_option_enabled,
            profiles::commands::move_profile_mod,
            profiles::commands::resolve_profile,
            profiles::clashes::profile_clashes,
            profiles::plan::preview_profile_plan,
            profiles::plan::preview_plan_page,
            reports::check_report_file,
            reports::send_report,
            updates::ready_to_update
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Moogle Workshop desktop");
}
