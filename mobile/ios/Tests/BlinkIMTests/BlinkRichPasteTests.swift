import XCTest
#if canImport(UIKit)
import UIKit
@testable import BlinkIM

@MainActor
final class BlinkRichPasteTests: XCTestCase {
    private func makeNamedPasteboard(_ suffix: String) -> UIPasteboard {
        let name = UIPasteboard.Name("dev.blinkim.tests.richpaste.\(suffix).\(UUID().uuidString)")
        let pb = UIPasteboard(name: name, create: true)!
        pb.items = []
        return pb
    }

    func testBlinkPasteTextViewConvertsRichHtmlToMarkdownAndGrowsMultiline() {
        let pb = makeNamedPasteboard("html")
        defer { UIPasteboard.remove(withName: pb.name) }

        let html = """
        <h2>富文本粘贴实测</h2>
        <p>包含 <strong>粗体</strong>、<code>cargo test</code> 与 <a href="https://blinkim.local">BlinkIM</a>。</p>
        <ul><li>条目一</li><li>条目二</li></ul>
        """
        let plain = "富文本粘贴实测\n包含 粗体、cargo test 与 BlinkIM。\n条目一\n条目二"
        pb.items = [[
            "public.html": Data(html.utf8),
            "public.utf8-plain-text": plain,
        ]]

        let tv = BlinkPasteTextView(frame: CGRect(x: 0, y: 0, width: 260, height: 34))
        tv.font = .systemFont(ofSize: 15)
        tv.textContainerInset = UIEdgeInsets(top: 7, left: 2, bottom: 7, right: 2)
        tv.pasteboard = pb

        tv.paste(nil)

        XCTAssertTrue(tv.text.contains("## 富文本粘贴实测"), "actual: \(tv.text ?? "")")
        XCTAssertTrue(tv.text.contains("**粗体**"), "actual: \(tv.text ?? "")")
        XCTAssertTrue(tv.text.contains("`cargo test`"), "actual: \(tv.text ?? "")")
        XCTAssertTrue(tv.text.contains("[BlinkIM](https://blinkim.local)"), "actual: \(tv.text ?? "")")
        XCTAssertTrue(tv.text.contains("- 条目一"), "actual: \(tv.text ?? "")")
        XCTAssertTrue(tv.text.contains("- 条目二"), "actual: \(tv.text ?? "")")

        let fit = tv.sizeThatFits(CGSize(width: 260, height: CGFloat.greatestFiniteMagnitude))
        XCTAssertGreaterThan(fit.height, 60, "multi-line pasted Markdown should expand composer height")
    }

    func testBlinkPasteTextViewConvertsRichRtfToMarkdown() throws {
        let pb = makeNamedPasteboard("rtf")
        defer { UIPasteboard.remove(withName: pb.name) }

        let attributed = NSMutableAttributedString(string: "Hello ")
        attributed.append(NSAttributedString(
            string: "Bold",
            attributes: [.font: UIFont.boldSystemFont(ofSize: 15)]
        ))
        attributed.append(NSAttributedString(string: " "))
        attributed.append(NSAttributedString(
            string: "Docs",
            attributes: [.link: URL(string: "https://blinkim.local/docs")!]
        ))
        let rtfData = try attributed.data(
            from: NSRange(location: 0, length: attributed.length),
            documentAttributes: [.documentType: NSAttributedString.DocumentType.rtf]
        )

        pb.items = [[
            "public.rtf": rtfData,
            "public.utf8-plain-text": "Hello Bold Docs",
        ]]

        let tv = BlinkPasteTextView()
        tv.pasteboard = pb
        tv.paste(nil)

        XCTAssertTrue(tv.text.contains("**Bold**"), "actual: \(tv.text ?? "")")
        XCTAssertTrue(tv.text.contains("[Docs](https://blinkim.local/docs)"), "actual: \(tv.text ?? "")")
    }

    func testBlinkPasteTextViewPlainTextDoesNotTriggerRichOverride() {
        let pb = makeNamedPasteboard("plain")
        defer { UIPasteboard.remove(withName: pb.name) }

        pb.items = [[
            "public.utf8-plain-text": "plain text without html",
        ]]

        XCTAssertNil(blinkReadRichPasteOverride(from: pb))
        XCTAssertEqual(blinkReadRichClipboardText(from: pb), "plain text without html")
    }
}
#endif
