// OCR spike (release plan 0.2.3, A2): render known text, degrade it like a scan or a phone photo, run Apple Vision
// on the result and report the character error rate. Nothing here touches real documents.
// Build and run: tests/manual/ocr-spike/run.sh
import Foundation
import CoreGraphics
import CoreText
import CoreImage
import CoreImage.CIFilterBuiltins
import Vision
import ImageIO
import UniformTypeIdentifiers

struct Degr { let name: String; let angle: Double; let blur: Double; let scale: Double; let noise: Double
              let contrast: Double; let brightness: Double; let shadow: Double; let jpeg: Double; let size: CGFloat }

let ladder: [Degr] = [
  Degr(name: "clean",        angle: 0,  blur: 0,   scale: 1,    noise: 0,    contrast: 1,    brightness: 0,    shadow: 0,   jpeg: 0,   size: 30),
  Degr(name: "small print",  angle: 0,  blur: 0,   scale: 1,    noise: 0,    contrast: 1,    brightness: 0,    shadow: 0,   jpeg: 0,   size: 20),
  Degr(name: "skew 2",       angle: 2,  blur: 0,   scale: 1,    noise: 0,    contrast: 1,    brightness: 0,    shadow: 0,   jpeg: 0,   size: 30),
  Degr(name: "skew 5 blur",  angle: 5,  blur: 0.8, scale: 1,    noise: 0,    contrast: 1,    brightness: 0,    shadow: 0,   jpeg: 0,   size: 30),
  Degr(name: "low res 0.5",  angle: 0,  blur: 0,   scale: 0.5,  noise: 0,    contrast: 1,    brightness: 0,    shadow: 0,   jpeg: 0,   size: 30),
  Degr(name: "low res 0.35", angle: 0,  blur: 0,   scale: 0.35, noise: 0,    contrast: 1,    brightness: 0,    shadow: 0,   jpeg: 0,   size: 30),
  Degr(name: "noisy scan",   angle: 1,  blur: 0.4, scale: 1,    noise: 0.25, contrast: 0.7,  brightness: 0,    shadow: 0,   jpeg: 0,   size: 30),
  Degr(name: "phone photo",  angle: 3,  blur: 1.0, scale: 1,    noise: 0,    contrast: 1,    brightness: 0,    shadow: 0.4, jpeg: 0.4, size: 30),
  Degr(name: "harsh photo",  angle: -4, blur: 1.2, scale: 0.6,  noise: 0,    contrast: 0.85, brightness: 0,    shadow: 0.5, jpeg: 0.3, size: 30),
  Degr(name: "faded copy",   angle: 0.5, blur: 0.6, scale: 1,   noise: 0.15, contrast: 0.45, brightness: 0.15, shadow: 0,   jpeg: 0,   size: 30),
  Degr(name: "small low res", angle: 0, blur: 0,   scale: 0.5,  noise: 0,    contrast: 1,    brightness: 0,    shadow: 0,   jpeg: 0,   size: 20),
  Degr(name: "small photo",  angle: 3,  blur: 0.8, scale: 1,    noise: 0,    contrast: 1,    brightness: 0,    shadow: 0.4, jpeg: 0.4, size: 20),
]
let fonts = ["Times New Roman", "Helvetica Neue", "Georgia", "Arial"]
let ci = CIContext()
let W = 1240, H = 900

func render(_ text: String, font: String, size: CGFloat) -> CGImage {
    let ctx = CGContext(data: nil, width: W, height: H, bitsPerComponent: 8, bytesPerRow: 0,
                        space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    ctx.setFillColor(CGColor(red: 0.97, green: 0.96, blue: 0.94, alpha: 1)); ctx.fill(CGRect(x: 0, y: 0, width: W, height: H))
    let f = CTFontCreateWithName(font as CFString, size, nil)
    var gap = CGFloat(size * 0.35)
    let style = withUnsafeBytes(of: &gap) { raw in
        CTParagraphStyleCreate([CTParagraphStyleSetting(spec: .lineSpacingAdjustment, valueSize: MemoryLayout<CGFloat>.size, value: raw.baseAddress!)], 1)
    }
    let attrs: [CFString: Any] = [kCTFontAttributeName: f, kCTForegroundColorAttributeName: CGColor(gray: 0.1, alpha: 1), kCTParagraphStyleAttributeName: style]
    let fs = CTFramesetterCreateWithAttributedString(CFAttributedStringCreate(nil, text as CFString, attrs as CFDictionary))
    let path = CGPath(rect: CGRect(x: 110, y: 110, width: W - 220, height: H - 220), transform: nil)
    CTFrameDraw(CTFramesetterCreateFrame(fs, CFRange(location: 0, length: 0), path, nil), ctx)
    return ctx.makeImage()!
}

func degrade(_ img: CGImage, _ d: Degr, seed: Int) -> CGImage {
    let rect = CGRect(x: 0, y: 0, width: W, height: H)
    var im = CIImage(cgImage: img)
    let paper = CIImage(color: CIColor(red: 0.97, green: 0.96, blue: 0.94)).cropped(to: rect)
    if d.angle != 0 {
        let t = CGAffineTransform(translationX: CGFloat(W) / 2, y: CGFloat(H) / 2).rotated(by: CGFloat(d.angle * .pi / 180))
            .translatedBy(x: -CGFloat(W) / 2, y: -CGFloat(H) / 2)
        im = im.transformed(by: t).composited(over: paper).cropped(to: rect)
    }
    if d.contrast != 1 || d.brightness != 0 {
        im = im.applyingFilter("CIColorControls", parameters: [kCIInputContrastKey: d.contrast, kCIInputBrightnessKey: d.brightness])
    }
    if d.shadow > 0 { // darker toward one corner, like uneven light on a phone photo
        let gf = CIFilter.linearGradient()
        gf.point0 = CGPoint(x: 0, y: H); gf.point1 = CGPoint(x: W, y: 0)
        gf.color0 = CIColor(red: 1, green: 1, blue: 1); gf.color1 = CIColor(red: 1 - d.shadow, green: 1 - d.shadow, blue: 1 - d.shadow)
        let g = gf.outputImage!.cropped(to: rect)
        im = im.applyingFilter("CIMultiplyCompositing", parameters: [kCIInputBackgroundImageKey: g])
    }
    if d.noise > 0 {
        let n = CIFilter(name: "CIRandomGenerator")!.outputImage!.transformed(by: CGAffineTransform(translationX: CGFloat(seed * 37), y: 0))
            .cropped(to: rect)
            .applyingFilter("CIColorMatrix", parameters: ["inputRVector": CIVector(x: CGFloat(d.noise), y: 0, z: 0, w: 0),
                "inputGVector": CIVector(x: CGFloat(d.noise), y: 0, z: 0, w: 0), "inputBVector": CIVector(x: CGFloat(d.noise), y: 0, z: 0, w: 0),
                "inputAVector": CIVector(x: 0, y: 0, z: 0, w: 0), "inputBiasVector": CIVector(x: CGFloat(1 - d.noise), y: CGFloat(1 - d.noise), z: CGFloat(1 - d.noise), w: 1)])
        im = im.applyingFilter("CIMultiplyCompositing", parameters: [kCIInputBackgroundImageKey: n])
    }
    if d.blur > 0 { im = im.clampedToExtent().applyingFilter("CIGaussianBlur", parameters: [kCIInputRadiusKey: d.blur]).cropped(to: rect) }
    if d.scale != 1 { im = im.applyingFilter("CILanczosScaleTransform", parameters: [kCIInputScaleKey: d.scale, kCIInputAspectRatioKey: 1]) }
    var out = ci.createCGImage(im, from: im.extent)!
    if d.jpeg > 0 { // a phone's compression
        let data = NSMutableData()
        let dest = CGImageDestinationCreateWithData(data, UTType.jpeg.identifier as CFString, 1, nil)!
        CGImageDestinationAddImage(dest, out, [kCGImageDestinationLossyCompressionQuality: d.jpeg] as CFDictionary)
        CGImageDestinationFinalize(dest)
        out = CGImageSourceCreateImageAtIndex(CGImageSourceCreateWithData(data, nil)!, 0, nil)!
    }
    return out
}

func recognise(_ img: CGImage, languages: [String]?) -> String {
    let req = VNRecognizeTextRequest()
    req.recognitionLevel = .accurate
    req.usesLanguageCorrection = false
    if let l = languages { req.recognitionLanguages = l; req.automaticallyDetectsLanguage = false } else { req.automaticallyDetectsLanguage = true }
    try? VNImageRequestHandler(cgImage: img, options: [:]).perform([req])
    let obs = (req.results ?? []).sorted { $0.boundingBox.maxY > $1.boundingBox.maxY }
    return obs.compactMap { $0.topCandidates(1).first?.string }.joined(separator: "\n")
}

func norm(_ s: String) -> [Character] {
    Array(s.precomposedStringWithCanonicalMapping.split(whereSeparator: { $0.isWhitespace }).joined(separator: " "))
}
func stripMarks(_ s: String) -> String {
    String(String.UnicodeScalarView(s.decomposedStringWithCanonicalMapping.unicodeScalars.filter { !($0.value >= 0x300 && $0.value <= 0x36F) }))
        .replacingOccurrences(of: "đ", with: "d").replacingOccurrences(of: "Đ", with: "D")
}
func lev<T: Equatable>(_ a: [T], _ b: [T]) -> Int {
    if a.isEmpty { return b.count }; if b.isEmpty { return a.count }
    var prev = Array(0...b.count), cur = [Int](repeating: 0, count: b.count + 1)
    for i in 1...a.count {
        cur[0] = i
        for j in 1...b.count { cur[j] = min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (a[i - 1] == b[j - 1] ? 0 : 1)) }
        swap(&prev, &cur)
    }
    return prev[b.count]
}
func cer(_ truth: String, _ got: String) -> Double { let t = norm(truth); return Double(lev(t, norm(got))) / Double(max(t.count, 1)) }
func cerPlain(_ truth: String, _ got: String) -> Double { cer(stripMarks(truth), stripMarks(got)) }
func wer(_ truth: String, _ got: String) -> Double {
    let t = truth.precomposedStringWithCanonicalMapping.split(whereSeparator: { $0.isWhitespace }).map(String.init)
    let g = got.precomposedStringWithCanonicalMapping.split(whereSeparator: { $0.isWhitespace }).map(String.init)
    return Double(lev(t, g)) / Double(max(t.count, 1))
}

if CommandLine.arguments.count > 2 && CommandLine.arguments[1] == "--make-eval" {
    makeEvalSet(CommandLine.arguments[2])
    exit(0)
}
let outDir = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "/tmp/ocr-spike"
try? FileManager.default.createDirectory(atPath: outDir, withIntermediateDirectories: true)
print("Vision languages (accurate):", (try? VNRecognizeTextRequest().supportedRecognitionLanguages()) ?? [])

struct Row { let lang: String; let level: String; let font: String; let c: Double; let cp: Double; let w: Double; let chars: Int }
var rows: [Row] = []
for (lang, texts, hint) in [("en", english, ["en-US"]), ("vi", vietnamese, ["vi-VT", "en-US"])] {
    for i in 0..<ladder.count {
        let text = texts[i % texts.count]
        let d = ladder[i], font = fonts[i % fonts.count]
        let img = degrade(render(text, font: font, size: d.size), d, seed: i + (lang == "vi" ? 50 : 0))
        if let dest = CGImageDestinationCreateWithURL(URL(fileURLWithPath: "\(outDir)/\(lang)-\(i).png") as CFURL, UTType.png.identifier as CFString, 1, nil) {
            CGImageDestinationAddImage(dest, img, nil); CGImageDestinationFinalize(dest)
        }
        for (mode, langs) in [("auto", nil), ("hint", hint)] as [(String, [String]?)] {
            let got = recognise(img, languages: langs)
            rows.append(Row(lang: lang + "/" + mode, level: d.name, font: font, c: cer(text, got), cp: cerPlain(text, got), w: wer(text, got), chars: norm(text).count))
        }
    }
}
func pct(_ x: Double) -> String { String(format: "%5.1f%%", x * 100) }
print("\nlang      level          font             CER    CER(no marks)  WER")
for r in rows { print(r.lang.padding(toLength: 9, withPad: " ", startingAt: 0), r.level.padding(toLength: 14, withPad: " ", startingAt: 0),
                      r.font.padding(toLength: 16, withPad: " ", startingAt: 0), pct(r.c), "   ", pct(r.cp), "      ", pct(r.w)) }
print("\nsummary (mean / median / worst CER; CER ignoring tone marks; mean WER)")
for key in ["en/auto", "en/hint", "vi/auto", "vi/hint"] {
    let rs = rows.filter { $0.lang == key }, cs = rs.map { $0.c }.sorted()
    print(key, "n=\(rs.count)", "mean", pct(cs.reduce(0, +) / Double(cs.count)), "median", pct(cs[cs.count / 2]), "worst", pct(cs.last!),
          "| no marks", pct(rs.map { $0.cp }.reduce(0, +) / Double(rs.count)), "| WER", pct(rs.map { $0.w }.reduce(0, +) / Double(rs.count)))
}
