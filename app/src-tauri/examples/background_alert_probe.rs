//! Contrôle non destructif de l’alerte sur deux instantanés d’un projet local.
use hp_core::{Image, Job};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
};
fn size(file: &mut File) -> u64 {
    let mut b = [0; 8];
    file.read_exact(&mut b).unwrap();
    u64::from_le_bytes(b)
}
fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("projet");
    let before: usize = args.next().expect("index avant").parse().unwrap();
    let after: usize = args.next().expect("index après").parse().unwrap();
    let mut file = File::open(path).unwrap();
    file.seek(SeekFrom::Start(8)).unwrap();
    let len = size(&mut file);
    let mut json = vec![0; len as usize];
    file.read_exact(&mut json).unwrap();
    let manifest: serde_json::Value = serde_json::from_slice(&json).unwrap();
    let mut images: Vec<(usize, Image)> = Vec::new();
    for index in 0..manifest["count"].as_u64().unwrap() as usize {
        let len = size(&mut file);
        if index == before || index == after {
            let mut bytes = vec![0; len as usize];
            file.read_exact(&mut bytes).unwrap();
            images.push((index, hp_io::read_xisf_bytes(&bytes).unwrap().image));
        } else {
            file.seek(SeekFrom::Current(len as i64)).unwrap();
        }
        if images.len() == 2 {
            break;
        }
    }
    let input = &images.iter().find(|(i, _)| *i == before).unwrap().1;
    let output = &images.iter().find(|(i, _)| *i == after).unwrap().1;
    let warning = hp_process::background_guard::suspect(input, output, &Job::new()).unwrap();
    println!(
        "{}",
        serde_json::json!({"backgroundWarning":warning,"before":before,"after":after,"width":input.width(),"height":input.height()})
    );
}
