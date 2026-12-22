#![forbid(unsafe_code)]

fn main() {
    let session = match replatform_app::session::build_alpha_session(
        replatform_app::AlphaNeighborhoodManifest::default(),
    ) {
        Ok(session) => session,
        Err(error) => {
            eprintln!("could not build alpha presentation session: {error:?}");
            std::process::exit(1);
        }
    };
    replatform_presentation::run_with_session(session);
}
