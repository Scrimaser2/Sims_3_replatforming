#![forbid(unsafe_code)]

fn main() {
    let session = match replatform_app::setup::build_new_game_session(
        replatform_app::setup::StarterNeighborhoodManifest::default(),
    ) {
        Ok(session) => session,
        Err(error) => {
            eprintln!("could not build new game session: {error:?}");
            std::process::exit(1);
        }
    };
    replatform_presentation::run_with_session(session);
}
