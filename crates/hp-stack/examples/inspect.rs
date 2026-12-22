fn main() {
    for p in std::env::args().skip(1) {
        println!("{:?}", hp_stack::inspect(std::path::Path::new(&p), false));
    }
}
