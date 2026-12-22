fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() == 3 && args[0] == "--restretch-graxpert" {
        if let Err(error) =
            hellophotons_lib::batch::restretch_graxpert(std::path::Path::new(&args[1]), std::path::Path::new(&args[2]))
        {
            eprintln!("ÉCHEC : {error}");
            std::process::exit(1);
        }
        return;
    }
    if !(3..=5).contains(&args.len()) {
        eprintln!(
            "Utilisation : default_pipeline SOURCE.fits REFERENCE.hellophotons DOSSIER_SORTIE [nxt-sxt-no-bxt] [QUANTITE_ETOILES]"
        );
        std::process::exit(2);
    }
    let source = std::path::Path::new(&args[0]);
    let reference = std::path::Path::new(&args[1]);
    let output = std::path::Path::new(&args[2]);
    let result = if args
        .get(3)
        .is_some_and(|s| s == "nxt-sxt-no-bxt" || s == "graxpert-nxt-sxt-no-bxt")
    {
        let amount = args
            .get(4)
            .map(|s| {
                s.to_string_lossy()
                    .parse::<u8>()
                    .expect("Quantité entière entre 0 et 100")
            })
            .unwrap_or(100);
        if args[3] == "graxpert-nxt-sxt-no-bxt" {
            hellophotons_lib::batch::run_graxpert_nxt_sxt(source, reference, output, amount)
        } else {
            hellophotons_lib::batch::run_nxt_sxt_no_blur(source, reference, output, amount)
        }
    } else if args.get(3).is_some_and(|s| s == "graxpert-only") {
        hellophotons_lib::batch::run_graxpert_only(source, reference, output)
    } else if args.len() == 3 {
        hellophotons_lib::batch::run_default(source, reference, output)
    } else {
        eprintln!("Profil inconnu");
        std::process::exit(2)
    };
    if let Err(error) = result {
        eprintln!("ÉCHEC : {error}");
        std::process::exit(1);
    }
}
