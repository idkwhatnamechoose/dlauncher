use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
struct Profile {
    name: String,
    version: String,
}

fn main() {
    let profile = Profile {
        name: "DLauncher".to_string(),
        version: "1.0.0".to_string(),
    };
    
    let json = serde_json::to_string_pretty(&profile).unwrap();
    println!("{}", json);
    println!("\nSerde works in GitHub Actions!");
}
