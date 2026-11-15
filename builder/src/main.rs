use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let mut args = std::env::args().skip(1);
    let kernel_binary_path = match args.next() {
        Some(path) => PathBuf::from(path),
        None => {
            // Build the kernel automatically if no path is given
            println!("[builder] Building HOLA OS kernel for x86_64-unknown-none...");
            let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
            let status = Command::new(&cargo)
                .args(["build", "--package", "kernel", "--target", "x86_64-unknown-none"])
                .status()
                .expect("Failed to execute cargo build for kernel");
            if !status.success() {
                eprintln!("[builder] Error: Kernel build failed!");
                std::process::exit(1);
            }
            PathBuf::from("target/x86_64-unknown-none/debug/kernel")
        }
    };

    if !kernel_binary_path.exists() {
        eprintln!("[builder] Error: Kernel binary not found at {:?}", kernel_binary_path);
        std::process::exit(1);
    }

    println!("[builder] Kernel binary located at: {:?}", kernel_binary_path);

    let out_dir = Path::new("target");
    std::fs::create_dir_all(out_dir).expect("Failed to create target directory");

    let bios_image_path = out_dir.join("holaos-bios.img");
    let uefi_image_path = out_dir.join("holaos-uefi.img");

    println!("[builder] Generating BIOS boot disk image: {:?}", bios_image_path);
    bootloader::BiosBoot::new(&kernel_binary_path)
        .create_disk_image(&bios_image_path)
        .expect("Failed to create BIOS disk image");
    println!("[builder] Successfully generated BIOS disk image at: {:?}", bios_image_path);

    println!("[builder] Generating UEFI boot disk image: {:?}", uefi_image_path);
    bootloader::UefiBoot::new(&kernel_binary_path)
        .create_disk_image(&uefi_image_path)
        .expect("Failed to create UEFI disk image");
    println!("[builder] Successfully generated UEFI disk image at: {:?}", uefi_image_path);

    println!("[builder] HOLA OS bootable images created successfully!");
}

