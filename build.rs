// Icône et nom de l'application dans l'exe : visibles dans l'explorateur Windows,
// la barre des tâches et le Gestionnaire des tâches (qui affiche « Recap »).
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico")
            .set("FileDescription", "Recap")
            .set("ProductName", "Recap")
            .set("InternalName", "recap")
            .set("OriginalFilename", "Recap.exe")
            .set("CompanyName", "Desarrh")
            .set("LegalCopyright", "")
            // Marqueur pour les autres applis (comme VigieCli) : options de ligne de commande prises en charge.
            .set("BilanCli", "resume chiffres photo commits");
        if let Err(e) = res.compile() {
            println!("cargo:warning=icône non intégrée : {e}");
        }
    }
}
