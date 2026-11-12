
use lightningcss::traits::Parse;
use lightningcss::values::color::CssColor;

fn main() {
    for s in &["hsl(none none none)", "hsl(120 none none)", "color-mix(in hsl, hsl(120deg 10% 20%), hsl(30deg 30% 40%))", "rgb(from red r g b)"] {
        let res = CssColor::parse_string(s);
        println!("{s} => {:?}", res);
    }
}
