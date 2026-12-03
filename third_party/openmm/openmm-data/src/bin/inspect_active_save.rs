use openmm_data::save::SaveFile;

fn main() {
    let path = r"C:\MM6\PlayMM6\data\Saves\autosave.mm6";

    println!("\n=== ACTIVE OPENMM SAVE ===");
    println!("File: {}", path);

    let save = SaveFile::open(path).expect("Could not open active autosave");
    let header = save.header();

    println!("Slot: {}", save.slot);
    println!("Header map: {}", header.map_name);
    println!("Detected current map: {:?}", save.detect_current_map());
    println!("Save name: {}", header.save_name);

    println!("\n=== MAP DATA IN SAVE ARCHIVE ===");
    for name in save.list_files() {
        let lower = name.to_lowercase();
        if lower.ends_with(".ddm") || lower.ends_with(".dlv") {
            println!("{}", name);
        }
    }
}
