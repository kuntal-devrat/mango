#!/usr/bin/env python3
import os
import math
from PIL import Image, ImageChops, ImageStat

def analyze_visual_parity():
    mango_path = "/tmp/rust_mango_full.png"
    chrome_path = "/tmp/rust_chrome_full.png"
    
    if not os.path.exists(mango_path) or not os.path.exists(chrome_path):
        print("Missing screenshot files")
        return
        
    im_mango = Image.open(mango_path).convert("RGB")
    im_chrome = Image.open(chrome_path).convert("RGB")
    
    mw, mh = im_mango.size
    cw, ch = im_chrome.size
    print(f"Mango dimensions:  {mw} x {mh}")
    print(f"Chrome dimensions: {cw} x {ch}")
    
    # Sections to inspect
    sections = [
        ("Navigation & Brand Header", 0, 110),
        ("Hero Banner & Get Started Button", 110, 420),
        ("Why Rust? (3 Column Feature Pitch)", 420, 1050),
        ("Code Snippets & Production Users", 1050, 2200),
        ("Get Involved & Thanks", 2200, 2900),
        ("Footer & Bottom Links", 2900, 3320)
    ]
    
    print("\n" + "="*70)
    print("SECTION-BY-SECTION VISUAL FIDELITY & PARITY REPORT")
    print("="*70)
    
    # Create diff image for inspection
    common_w = min(mw, cw)
    common_h = min(mh, ch)
    
    crop_m = im_mango.crop((0, 0, common_w, common_h))
    crop_c = im_chrome.crop((0, 0, common_w, common_h))
    
    diff = ImageChops.difference(crop_m, crop_c)
    diff.save("/tmp/rust_visual_diff.png")
    
    # Side-by-side collage
    side_by_side = Image.new("RGB", (common_w * 2 + 10, common_h), (30, 30, 30))
    side_by_side.paste(crop_m, (0, 0))
    side_by_side.paste(crop_c, (common_w + 10, 0))
    side_by_side.save("/tmp/rust_side_by_side.png")
    print("Created visual diff: /tmp/rust_visual_diff.png")
    print("Created side-by-side comparison: /tmp/rust_side_by_side.png")
    
    for name, top, bottom in sections:
        b_actual = min(bottom, common_h)
        if top >= b_actual:
            continue
        sub_m = crop_m.crop((0, top, common_w, b_actual))
        sub_c = crop_c.crop((0, top, common_w, b_actual))
        sub_diff = ImageChops.difference(sub_m, sub_c)
        stat = ImageStat.Stat(sub_diff)
        # RMS error per channel
        rms = math.sqrt(sum(s**2 for s in stat.mean) / len(stat.mean))
        # Percent of pixels within delta threshold 25 (out of 255)
        diff_data = list(sub_diff.getdata())
        close_pixels = sum(1 for (r, g, b) in diff_data if max(r, g, b) < 30)
        match_pct = (close_pixels / len(diff_data)) * 100.0
        
        print(f"\n[{name}] (Y: {top}px .. {b_actual}px)")
        print(f"  Pixel Match Rate: {match_pct:.2f}%")
        print(f"  Color RMS Delta:  {rms:.2f} / 255")

if __name__ == "__main__":
    analyze_visual_parity()
