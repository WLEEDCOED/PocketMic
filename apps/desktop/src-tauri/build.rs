fn main() {
    for key in [
        "POCKETMIC_APP_URL",
        "POCKETMIC_SUPABASE_URL",
        "POCKETMIC_SUPABASE_PUBLISHABLE_KEY",
    ] {
        println!("cargo:rerun-if-env-changed={key}");
    }
    tauri_build::build();
}
