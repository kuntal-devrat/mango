use super::get_context_container_size;

#[derive(Clone, Copy, Debug)]
pub(crate) struct ValueWithUnit {
    pub(crate) val: f32,
    pub(crate) is_angle: bool,
}

impl ValueWithUnit {
    pub(crate) fn new_num(val: f32) -> Self {
        Self {
            val,
            is_angle: false,
        }
    }
    pub(crate) fn new_angle(val: f32) -> Self {
        Self {
            val,
            is_angle: true,
        }
    }
}

pub(crate) struct MathParser<'a> {
    chars: std::iter::Peekable<std::str::CharIndices<'a>>,
    src: &'a str,
    vars: &'a [(&'static str, f32)],
    pct_scale: f32,
}

impl<'a> MathParser<'a> {
    pub(crate) fn new(src: &'a str, vars: &'a [(&'static str, f32)], pct_scale: f32) -> Self {
        Self {
            chars: src.char_indices().peekable(),
            src,
            vars,
            pct_scale,
        }
    }

    fn skip_whitespace(&mut self) {
        while let Some(&(_, c)) = self.chars.peek() {
            if c.is_whitespace() {
                self.chars.next();
            } else {
                break;
            }
        }
    }

    pub(crate) fn parse_expr(&mut self) -> Option<ValueWithUnit> {
        let mut left = self.parse_term()?;
        loop {
            self.skip_whitespace();
            if let Some(&(_, '+')) = self.chars.peek() {
                self.chars.next();
                let right = self.parse_term()?;
                left = ValueWithUnit {
                    val: left.val + right.val,
                    is_angle: left.is_angle || right.is_angle,
                };
            } else if let Some(&(_, '-')) = self.chars.peek() {
                self.chars.next();
                let right = self.parse_term()?;
                left = ValueWithUnit {
                    val: left.val - right.val,
                    is_angle: left.is_angle || right.is_angle,
                };
            } else {
                break;
            }
        }
        Some(left)
    }

    fn parse_term(&mut self) -> Option<ValueWithUnit> {
        let mut left = self.parse_factor()?;
        loop {
            self.skip_whitespace();
            if let Some(&(_, '*')) = self.chars.peek() {
                self.chars.next();
                let right = self.parse_factor()?;
                left = ValueWithUnit {
                    val: left.val * right.val,
                    is_angle: left.is_angle != right.is_angle,
                };
            } else if let Some(&(_, '/')) = self.chars.peek() {
                self.chars.next();
                let right = self.parse_factor()?;
                if right.val.abs() < 1e-9 {
                    return None;
                }
                left = ValueWithUnit {
                    val: left.val / right.val,
                    is_angle: left.is_angle && !right.is_angle,
                };
            } else {
                break;
            }
        }
        Some(left)
    }

    fn parse_comma_args(&mut self) -> Option<Vec<ValueWithUnit>> {
        let mut args = Vec::new();
        self.skip_whitespace();
        if let Some(&(_, ')')) = self.chars.peek() {
            return Some(args);
        }
        let first = self.parse_expr()?;
        args.push(first);
        loop {
            self.skip_whitespace();
            if let Some(&(_, ',')) = self.chars.peek() {
                self.chars.next();
                let next = self.parse_expr()?;
                args.push(next);
            } else {
                break;
            }
        }
        Some(args)
    }

    fn parse_factor(&mut self) -> Option<ValueWithUnit> {
        self.skip_whitespace();
        if let Some(&(_, '+')) = self.chars.peek() {
            self.chars.next();
            self.parse_factor()
        } else if let Some(&(_, '-')) = self.chars.peek() {
            self.chars.next();
            let mut v = self.parse_factor()?;
            v.val = -v.val;
            Some(v)
        } else if let Some(&(_, '(')) = self.chars.peek() {
            self.chars.next();
            let val = self.parse_expr()?;
            self.skip_whitespace();
            if let Some(&(_, ')')) = self.chars.peek() {
                self.chars.next();
                Some(val)
            } else {
                None
            }
        } else {
            self.parse_atom()
        }
    }

    fn parse_atom(&mut self) -> Option<ValueWithUnit> {
        self.skip_whitespace();
        let start = match self.chars.peek() {
            Some(&(i, _)) => i,
            None => return None,
        };

        let mut end = start;
        while let Some(&(i, c)) = self.chars.peek() {
            if c.is_alphanumeric() || c == '.' || c == '-' || c == '_' || c == '%' {
                self.chars.next();
                end = i + c.len_utf8();
            } else {
                break;
            }
        }

        if start == end {
            return None;
        }

        let token = &self.src[start..end];
        let lower = token.to_ascii_lowercase();

        self.skip_whitespace();
        if let Some(&(_, '(')) = self.chars.peek() {
            self.chars.next();
            let args = self.parse_comma_args()?;
            self.skip_whitespace();
            if let Some(&(_, ')')) = self.chars.peek() {
                self.chars.next();
                return match lower.as_str() {
                    "calc" => args.first().copied(),
                    "sign" => {
                        let a = args.first()?;
                        let s = if a.val > 0.0 {
                            1.0
                        } else if a.val < 0.0 {
                            -1.0
                        } else {
                            0.0
                        };
                        Some(ValueWithUnit::new_num(s))
                    }
                    "sin" => {
                        let a = args.first()?;
                        let rad = if a.is_angle {
                            a.val.to_radians()
                        } else {
                            a.val
                        };
                        Some(ValueWithUnit::new_num(rad.sin()))
                    }
                    "cos" => {
                        let a = args.first()?;
                        let rad = if a.is_angle {
                            a.val.to_radians()
                        } else {
                            a.val
                        };
                        Some(ValueWithUnit::new_num(rad.cos()))
                    }
                    "tan" => {
                        let a = args.first()?;
                        let rad = if a.is_angle {
                            a.val.to_radians()
                        } else {
                            a.val
                        };
                        Some(ValueWithUnit::new_num(rad.tan()))
                    }
                    "asin" => {
                        let a = args.first()?;
                        Some(ValueWithUnit::new_angle(a.val.asin().to_degrees()))
                    }
                    "acos" => {
                        let a = args.first()?;
                        Some(ValueWithUnit::new_angle(a.val.acos().to_degrees()))
                    }
                    "atan" => {
                        let a = args.first()?;
                        Some(ValueWithUnit::new_angle(a.val.atan().to_degrees()))
                    }
                    "atan2" => {
                        if args.len() < 2 {
                            return None;
                        }
                        Some(ValueWithUnit::new_angle(
                            args[0].val.atan2(args[1].val).to_degrees(),
                        ))
                    }
                    "sqrt" => {
                        let a = args.first()?;
                        Some(ValueWithUnit::new_num(a.val.sqrt()))
                    }
                    "abs" => {
                        let a = args.first()?;
                        Some(ValueWithUnit {
                            val: a.val.abs(),
                            is_angle: a.is_angle,
                        })
                    }
                    "pow" => {
                        if args.len() < 2 {
                            return None;
                        }
                        Some(ValueWithUnit::new_num(args[0].val.powf(args[1].val)))
                    }
                    "clamp" => {
                        if args.len() < 3 {
                            return None;
                        }
                        let min = args[0].val;
                        let val = args[1].val;
                        let max = args[2].val;
                        Some(ValueWithUnit {
                            val: val.clamp(min, max),
                            is_angle: args[1].is_angle,
                        })
                    }
                    "min" => {
                        let mut m = args.first()?.val;
                        let is_angle = args.first()?.is_angle;
                        for a in &args[1..] {
                            if a.val < m {
                                m = a.val;
                            }
                        }
                        Some(ValueWithUnit { val: m, is_angle })
                    }
                    "max" => {
                        let mut m = args.first()?.val;
                        let is_angle = args.first()?.is_angle;
                        for a in &args[1..] {
                            if a.val > m {
                                m = a.val;
                            }
                        }
                        Some(ValueWithUnit { val: m, is_angle })
                    }
                    "sibling-index" => Some(ValueWithUnit::new_num(1.0)),
                    _ => args.first().copied(),
                };
            }
            return None;
        }

        if lower == "pi" {
            return Some(ValueWithUnit::new_num(std::f32::consts::PI));
        }
        if lower == "e" {
            return Some(ValueWithUnit::new_num(std::f32::consts::E));
        }
        if lower == "sibling-index" {
            return Some(ValueWithUnit::new_num(1.0));
        }

        for &(var_name, var_val) in self.vars {
            if lower == var_name {
                return Some(ValueWithUnit::new_num(var_val));
            }
        }

        if let Some(pct) = lower.strip_suffix('%') {
            let n = pct.trim().parse::<f32>().ok()?;
            return Some(ValueWithUnit::new_num((n / 100.0) * self.pct_scale));
        }

        if let Some(deg) = lower.strip_suffix("deg") {
            let n = deg.trim().parse::<f32>().ok()?;
            return Some(ValueWithUnit::new_angle(n));
        }
        if let Some(grad) = lower.strip_suffix("grad") {
            let n = grad.trim().parse::<f32>().ok()?;
            return Some(ValueWithUnit::new_angle(n * 360.0 / 400.0));
        }
        if let Some(rad) = lower.strip_suffix("rad") {
            let n = rad.trim().parse::<f32>().ok()?;
            return Some(ValueWithUnit::new_angle(n * (180.0 / std::f32::consts::PI)));
        }
        if let Some(turn) = lower.strip_suffix("turn") {
            let n = turn.trim().parse::<f32>().ok()?;
            return Some(ValueWithUnit::new_angle(n * 360.0));
        }
        if let Some(px) = lower.strip_suffix("px") {
            let n = px.trim().parse::<f32>().ok()?;
            return Some(ValueWithUnit::new_num(n));
        }
        if let Some(em) = lower.strip_suffix("em") {
            let n = em.trim().parse::<f32>().ok()?;
            return Some(ValueWithUnit::new_num(n * 16.0));
        }
        if let Some(rem) = lower.strip_suffix("rem") {
            let n = rem.trim().parse::<f32>().ok()?;
            return Some(ValueWithUnit::new_num(n * 16.0));
        }
        if let Some(cqw) = lower.strip_suffix("cqw") {
            let n = cqw.trim().parse::<f32>().ok()?;
            let container_size = get_context_container_size();
            return Some(ValueWithUnit::new_num((n / 100.0) * container_size));
        }
        if let Some(cqh) = lower.strip_suffix("cqh") {
            let n = cqh.trim().parse::<f32>().ok()?;
            let container_size = get_context_container_size();
            return Some(ValueWithUnit::new_num((n / 100.0) * container_size));
        }
        if let Some(cqi) = lower.strip_suffix("cqi") {
            let n = cqi.trim().parse::<f32>().ok()?;
            let container_size = get_context_container_size();
            return Some(ValueWithUnit::new_num((n / 100.0) * container_size));
        }
        if let Some(cqb) = lower.strip_suffix("cqb") {
            let n = cqb.trim().parse::<f32>().ok()?;
            let container_size = get_context_container_size();
            return Some(ValueWithUnit::new_num((n / 100.0) * container_size));
        }

        lower.parse::<f32>().ok().map(ValueWithUnit::new_num)
    }
}
