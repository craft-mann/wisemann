// The scanned subset of the evaluation set (release plan 0.2.3, A3): ten invented one-page documents, five English and
// five Vietnamese, each drawn and then degraded like a scan or a phone photo. The text is ours, so the files can be
// published. `make-eval.sh` writes the files, the ground-truth text next to them and the questions.
import Foundation
import CoreGraphics
import ImageIO
import UniformTypeIdentifiers

struct EvalDoc {
    let file: String      // output name, `.pdf` (a scanner's PDF) or `.jpg` (a photo)
    let lang: String
    let level: Int        // index into `ladder`
    let text: String
    // (question, answer, quote from `text`)
    let qa: [(String, String, String)]
    // a question that rests on a wrong detail: (question, why)
    let false_premise: (String, String)?
}

let evalDocs: [EvalDoc] = [
  EvalDoc(file: "en-storage-unit.pdf", lang: "en", level: 2,
    text: "Harbour Self Storage: notice to renters\n\nUnit 14B is rented at 95 dollars a month, payable on the 3rd of each month by bank transfer. A late fee of 12 dollars is added after 10 days. Renters may visit between 7 in the morning and 9 at night.\n\nThe gate code changes on 1 March. New codes are sent by text message to the number on the contract. Anyone who loses a key pays 15 dollars for a new one.",
    qa: [("How much is the monthly rent for unit 14B?", "95 dollars a month.", "Unit 14B is rented at 95 dollars a month"),
         ("What is the late fee on the storage unit and when does it apply?", "12 dollars, added after 10 days.", "A late fee of 12 dollars is added after 10 days.")],
    false_premise: ("How much is the 50 dollar deposit for unit 14B refunded when the renter leaves?", "No deposit is mentioned; a replacement key costs 15 dollars.")),
  EvalDoc(file: "en-clinic-hours.jpg", lang: "en", level: 7,
    text: "Lakeside Family Clinic: opening hours\n\nThe clinic is open Monday to Friday from 8:30 in the morning to 5 in the afternoon, and on Saturday from 9 to 12. It is closed on Sunday and on public holidays.\n\nThe flu vaccine costs 22 dollars and no appointment is needed. To book a check-up, call the front desk on 555 0142 or use the form at reception.",
    qa: [("What are the clinic's opening hours on Saturday?", "From 9 to 12.", "and on Saturday from 9 to 12"),
         ("How much does the flu vaccine cost at the clinic?", "22 dollars, with no appointment.", "The flu vaccine costs 22 dollars and no appointment is needed.")],
    false_premise: ("What time does the clinic open on Sunday?", "The clinic is closed on Sunday.")),
  EvalDoc(file: "en-pancake-card.pdf", lang: "en", level: 6,
    text: "Grandma's pancakes\n\nMix 200 grams of flour, 2 spoons of sugar and a pinch of salt. Add 2 eggs and 300 millilitres of milk and whisk until smooth. Rest the batter for 15 minutes.\n\nHeat a pan with a little butter. Pour in one ladle of batter and cook for 2 minutes on each side. The recipe makes about 8 pancakes.",
    qa: [("How long should the pancake batter rest?", "15 minutes.", "Rest the batter for 15 minutes."),
         ("How many pancakes does the recipe make?", "About 8.", "The recipe makes about 8 pancakes.")],
    false_premise: nil),
  EvalDoc(file: "en-bus-timetable.jpg", lang: "en", level: 8,
    text: "Route 42 timetable, weekdays\n\nThe first bus leaves Central Station at 6:10 and the last at 22:40. Buses run every 15 minutes between 7 and 19, and every 30 minutes at other times.\n\nA single ticket costs 2 dollars 50 and is valid for 90 minutes. Children under 6 travel free. A day pass costs 7 dollars.",
    qa: [("When does the last Route 42 bus leave Central Station?", "At 22:40.", "the last at 22:40"),
         ("How long is a single ticket valid on Route 42?", "90 minutes.", "is valid for 90 minutes")],
    false_premise: ("How much is the monthly pass on Route 42?", "Only single tickets and a 7 dollar day pass are listed.")),
  EvalDoc(file: "en-warranty.pdf", lang: "en", level: 4,
    text: "Warranty terms: Model T200 kettle\n\nThis product is covered for 24 months from the date of purchase. The warranty covers faulty parts and workmanship. It does not cover scale build-up, damage from dropping, or use with a different power base.\n\nTo make a claim, send the receipt and the serial number to the service address. Repairs take up to 14 days.",
    qa: [("How long is the warranty on the T200 kettle?", "24 months from purchase.", "This product is covered for 24 months from the date of purchase."),
         ("How many days can a repair take under the warranty?", "Up to 14 days.", "Repairs take up to 14 days.")],
    false_premise: nil),
  EvalDoc(file: "vi-kho-bai.pdf", lang: "vi", level: 2,
    text: "Kho Hải Cảng: thông báo cho khách thuê\n\nKho số 14B có giá thuê 1.900.000 đồng mỗi tháng, thanh toán vào ngày mùng 3 hằng tháng bằng chuyển khoản. Nếu trễ quá 10 ngày sẽ bị tính thêm phí 240.000 đồng. Khách được vào kho từ 7 giờ sáng đến 9 giờ tối.\n\nMã cổng sẽ đổi vào ngày 1 tháng 3. Mã mới được gửi bằng tin nhắn đến số điện thoại ghi trong hợp đồng. Người làm mất chìa khóa phải trả 300.000 đồng để làm chìa mới.",
    qa: [("Giá thuê hằng tháng của kho số 14B là bao nhiêu?", "1.900.000 đồng mỗi tháng.", "Kho số 14B có giá thuê 1.900.000 đồng mỗi tháng"),
         ("Làm mất chìa khóa kho thì phải trả bao nhiêu?", "300.000 đồng.", "Người làm mất chìa khóa phải trả 300.000 đồng để làm chìa mới.")],
    false_premise: ("Tiền đặt cọc 5.000.000 đồng của kho 14B được hoàn lại khi nào?", "Tài liệu không nói đến tiền đặt cọc.")),
  EvalDoc(file: "vi-phong-kham.jpg", lang: "vi", level: 7,
    text: "Phòng khám Gia đình Bên Hồ: giờ làm việc\n\nPhòng khám mở cửa từ thứ Hai đến thứ Sáu, từ 8 giờ 30 sáng đến 5 giờ chiều, và thứ Bảy từ 9 giờ đến 12 giờ. Phòng khám nghỉ vào Chủ nhật và các ngày lễ.\n\nVắc-xin cúm giá 550.000 đồng và không cần hẹn trước. Để đặt lịch khám tổng quát, vui lòng gọi quầy lễ tân theo số 555 0142 hoặc điền mẫu tại quầy.",
    qa: [("Phòng khám làm việc đến mấy giờ vào thứ Bảy?", "Đến 12 giờ.", "và thứ Bảy từ 9 giờ đến 12 giờ"),
         ("Tiêm vắc-xin cúm ở phòng khám giá bao nhiêu?", "550.000 đồng, không cần hẹn trước.", "Vắc-xin cúm giá 550.000 đồng và không cần hẹn trước.")],
    false_premise: ("Phòng khám mở cửa lúc mấy giờ vào Chủ nhật?", "Phòng khám nghỉ vào Chủ nhật.")),
  EvalDoc(file: "vi-banh-xeo.pdf", lang: "vi", level: 6,
    text: "Bánh kếp của bà\n\nTrộn 200 gam bột mì, 2 muỗng đường và một chút muối. Thêm 2 quả trứng và 300 mililít sữa rồi đánh cho đến khi mịn. Để bột nghỉ 15 phút.\n\nLàm nóng chảo với một ít bơ. Múc một muôi bột vào chảo và chiên mỗi mặt 2 phút. Công thức này làm được khoảng 8 chiếc bánh.",
    qa: [("Phải để bột bánh nghỉ bao lâu?", "15 phút.", "Để bột nghỉ 15 phút."),
         ("Công thức này làm được bao nhiêu chiếc bánh?", "Khoảng 8 chiếc.", "Công thức này làm được khoảng 8 chiếc bánh.")],
    false_premise: nil),
  EvalDoc(file: "vi-xe-buyt.jpg", lang: "vi", level: 8,
    text: "Lịch trình tuyến xe buýt 42, các ngày trong tuần\n\nChuyến đầu tiên rời ga Trung tâm lúc 6 giờ 10 và chuyến cuối lúc 22 giờ 40. Xe chạy 15 phút một chuyến từ 7 giờ đến 19 giờ, và 30 phút một chuyến vào các giờ khác.\n\nVé lượt giá 12.000 đồng và có giá trị trong 90 phút. Trẻ em dưới 6 tuổi được đi miễn phí. Vé ngày giá 35.000 đồng.",
    qa: [("Chuyến xe buýt 42 cuối cùng rời ga Trung tâm lúc mấy giờ?", "Lúc 22 giờ 40.", "chuyến cuối lúc 22 giờ 40"),
         ("Vé lượt của tuyến 42 có giá trị trong bao lâu?", "90 phút.", "và có giá trị trong 90 phút")],
    false_premise: ("Vé tháng của tuyến 42 giá bao nhiêu?", "Chỉ có vé lượt và vé ngày 35.000 đồng.")),
  EvalDoc(file: "vi-bao-hanh.pdf", lang: "vi", level: 4,
    text: "Điều khoản bảo hành: ấm đun nước model T200\n\nSản phẩm được bảo hành 24 tháng kể từ ngày mua. Bảo hành áp dụng cho lỗi linh kiện và lỗi gia công. Bảo hành không áp dụng cho cặn vôi, hư hỏng do rơi, hoặc khi dùng với đế điện khác.\n\nĐể yêu cầu bảo hành, hãy gửi hóa đơn và số sê-ri đến địa chỉ dịch vụ. Việc sửa chữa mất tối đa 14 ngày.",
    qa: [("Ấm đun nước T200 được bảo hành trong bao lâu?", "24 tháng kể từ ngày mua.", "Sản phẩm được bảo hành 24 tháng kể từ ngày mua."),
         ("Việc sửa chữa theo bảo hành mất tối đa bao nhiêu ngày?", "Tối đa 14 ngày.", "Việc sửa chữa mất tối đa 14 ngày.")],
    false_premise: nil),
]

func jsonString(_ s: String) -> String {
    let d = try! JSONSerialization.data(withJSONObject: [s], options: [])
    let a = String(data: d, encoding: .utf8)!
    return String(a.dropFirst().dropLast())
}

func writePDF(_ img: CGImage, to url: URL) {
    // A scanner's PDF: one page, the picture and nothing else. 200 dpi.
    var box = CGRect(x: 0, y: 0, width: CGFloat(img.width) * 72 / 200, height: CGFloat(img.height) * 72 / 200)
    guard let ctx = CGContext(url as CFURL, mediaBox: &box, nil) else { return }
    ctx.beginPDFPage(nil); ctx.draw(img, in: box); ctx.endPDFPage(); ctx.closePDF()
}

func writeJPEG(_ img: CGImage, to url: URL) {
    let dest = CGImageDestinationCreateWithURL(url as CFURL, UTType.jpeg.identifier as CFString, 1, nil)!
    CGImageDestinationAddImage(dest, img, [kCGImageDestinationLossyCompressionQuality: 0.6] as CFDictionary)
    CGImageDestinationFinalize(dest)
}

/// Writes `scans/` (the documents), `truth/` (their text, for the error rate) and `scans.jsonl` (the questions).
func makeEvalSet(_ out: String) {
    let fm = FileManager.default
    for d in ["scans", "truth"] { try? fm.createDirectory(atPath: "\(out)/\(d)", withIntermediateDirectories: true) }
    var lines: [String] = []
    var n = 0
    for (i, doc) in evalDocs.enumerated() {
        let d = ladder[doc.level], font = fonts[i % fonts.count]
        let img = degrade(render(doc.text, font: font, size: d.size), d, seed: i + 100)
        let url = URL(fileURLWithPath: "\(out)/scans/\(doc.file)")
        if doc.file.hasSuffix(".pdf") { writePDF(img, to: url) } else { writeJPEG(img, to: url) }
        try! doc.text.write(toFile: "\(out)/truth/\(doc.file).txt", atomically: true, encoding: .utf8)
        for (q, a, quote) in doc.qa {
            precondition(doc.text.contains(quote), "quote not in text: \(quote)")
            n += 1
            lines.append("{\"id\": \"sc-\(String(format: "%03d", n))\", \"lang\": \"\(doc.lang)\", \"kind\": \"answerable\", \"question\": \(jsonString(q)), \"gold\": [{\"file\": \(jsonString(doc.file)), \"quote\": \(jsonString(quote))}], \"answer\": \(jsonString(a))}")
        }
        if let (q, why) = doc.false_premise {
            n += 1
            let first = doc.text.split(separator: "\n").dropFirst(1).first.map(String.init) ?? doc.text
            lines.append("{\"id\": \"sc-\(String(format: "%03d", n))\", \"lang\": \"\(doc.lang)\", \"kind\": \"false_premise\", \"question\": \(jsonString(q)), \"nearest\": [{\"file\": \(jsonString(doc.file)), \"quote\": \(jsonString(first))}], \"why\": \(jsonString(why))}")
        }
    }
    try! (lines.joined(separator: "\n") + "\n").write(toFile: "\(out)/scans.jsonl", atomically: true, encoding: .utf8)
    print("wrote \(evalDocs.count) documents and \(n) questions to \(out)")
}
