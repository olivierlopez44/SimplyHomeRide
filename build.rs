// Icône et nom intégrés à simplyhomeride.exe (Explorateur, barre des tâches, installeur).
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "SimplyHomeRide");
        res.set("FileDescription", "SimplyHomeRide");
        res.compile().expect("ressource Windows (icône) : échec de compilation");
    }
}
