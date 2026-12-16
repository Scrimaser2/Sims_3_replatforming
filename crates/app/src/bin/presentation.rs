#![forbid(unsafe_code)]

fn main() {
    let fixture = match replatform_app::build_alpha_neighborhood(
        replatform_app::AlphaNeighborhoodManifest::default(),
    ) {
        Ok(fixture) => fixture,
        Err(error) => {
            eprintln!("could not build alpha presentation fixture: {error:?}");
            std::process::exit(1);
        }
    };
    replatform_presentation::run_with_startup(replatform_presentation::PresentationStartup {
        world: fixture.world,
        context: fixture.context,
        district: fixture.district,
        streaming: fixture.streaming,
    });
}
