// Runs the shop readers on kept screenshots.
//   shop_eval mari PNG..       Mari's six deals on each
//   shop_eval grid PNG..       the products of a tab's page
//   shop_eval details PNG..    the rows View Details shows on each
//   shop_eval preview PNG..    the entries Chest Preview shows on each
use hf_market::shop::{details, mari, preview, products};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    for path in &args[1..] {
        let img = image::open(path).unwrap().to_rgba8();
        println!("{path}");
        match args[0].as_str() {
            "mari" => println!("{:?}", mari::read_deals(&img)),
            "grid" => {
                for p in (0..18).filter_map(|i| products::tile(&img, "", i).transpose()) {
                    println!("{p:?}");
                }
            }
            "preview" => match preview::window(&img) {
                Some(at) => {
                    println!("  window at {at:?}");
                    for k in 0..10 {
                        println!("  {:?}", preview::row(&img, at, k));
                    }
                }
                None => println!("  no Chest Preview"),
            },
            _ => match details::window(&img) {
                Some(dx) => {
                    for k in 0..11 {
                        println!("  {:?}", details::row(&img, dx, k));
                    }
                }
                None => println!("  no View Details"),
            },
        }
    }
}
