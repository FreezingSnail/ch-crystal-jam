use std::io::{self, Read};

fn main() -> Result<(), String> {
    let mut input = String::new();
    io::stdin()
        .read_to_string(&mut input)
        .map_err(|error| error.to_string())?;
    let rows = input.lines().map(str::to_owned).collect::<Vec<_>>();
    let proof = coreward_puzzles::expert::analyze(&rows, 1_000_000)?;
    println!(
        "plans={}\nopenings={}\nmin_energy={}\nmin_cuts={}\nstates={}\nroute={}\nmiss={}",
        proof.plans,
        proof.openings,
        proof.min_energy,
        proof.min_cuts,
        proof.states,
        proof.route,
        proof.miss
    );
    Ok(())
}
