fn main() {
    // `sqlx::migrate!` embeds these files; a new one must trigger a rebuild.
    println!("cargo:rerun-if-changed=migrations");
    #[cfg(feature = "desktop")]
    tauri_build::build()
}
