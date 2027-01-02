import SwiftUI
#if canImport(UIKit)
import UIKit

/// Multi-line composer text input that intercepts `paste(_:)` to convert rich clipboard
/// HTML/RTF (`public.html` / `public.rtf`) into BlinkIM's basic Markdown subset.
struct ChatRichTextInput: View {
    @Binding var text: String
    @Binding var isFocused: Bool
    let placeholder: String
    let fontSize: CGFloat
    let textColor: Color
    let placeholderColor: Color
    let tintColor: Color

    @State private var measuredHeight: CGFloat = 34

    private var minHeight: CGFloat { 34 }
    private var maxHeight: CGFloat { ceil(fontSize * 1.35 * 4 + 14) }

    var body: some View {
        ZStack(alignment: .topLeading) {
            if text.isEmpty {
                Text(placeholder)
                    .font(.system(size: fontSize))
                    .foregroundStyle(placeholderColor)
                    .padding(.horizontal, 6)
                    .padding(.vertical, 7)
                    .allowsHitTesting(false)
            }
            RichPasteTextViewRepresentable(
                text: $text,
                isFocused: $isFocused,
                measuredHeight: $measuredHeight,
                placeholder: placeholder,
                fontSize: fontSize,
                maxHeight: maxHeight,
                textColor: UIColor(textColor),
                tintColor: UIColor(tintColor)
            )
            .frame(height: min(max(measuredHeight, minHeight), maxHeight))
        }
    }
}

internal final class BlinkPasteTextView: UITextView {
    var pasteboard: UIPasteboard = .general

    override func paste(_ sender: Any?) {
        if let markdown = blinkReadRichPasteOverride(from: pasteboard) {
            insertText(markdown)
            return
        }
        super.paste(sender)
    }
}

private struct RichPasteTextViewRepresentable: UIViewRepresentable {
    @Binding var text: String
    @Binding var isFocused: Bool
    @Binding var measuredHeight: CGFloat
    let placeholder: String
    let fontSize: CGFloat
    let maxHeight: CGFloat
    let textColor: UIColor
    let tintColor: UIColor

    func makeCoordinator() -> Coordinator {
        Coordinator(self)
    }

    func makeUIView(context: Context) -> BlinkPasteTextView {
        let tv = BlinkPasteTextView()
        tv.delegate = context.coordinator
        tv.backgroundColor = .clear
        tv.font = .systemFont(ofSize: fontSize)
        tv.textColor = textColor
        tv.tintColor = tintColor
        tv.accessibilityLabel = placeholder
        tv.textContainerInset = UIEdgeInsets(top: 7, left: 2, bottom: 7, right: 2)
        tv.isScrollEnabled = false
        tv.showsVerticalScrollIndicator = false
        tv.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        tv.text = text
        return tv
    }

    func updateUIView(_ uiView: BlinkPasteTextView, context: Context) {
        context.coordinator.parent = self
        if uiView.text != text {
            uiView.text = text
        }
        if uiView.font?.pointSize != fontSize {
            uiView.font = .systemFont(ofSize: fontSize)
        }
        uiView.textColor = textColor
        uiView.tintColor = tintColor
        uiView.accessibilityLabel = placeholder
        context.coordinator.recalculateHeight(uiView)

        if isFocused && !uiView.isFirstResponder {
            DispatchQueue.main.async {
                if self.isFocused && !uiView.isFirstResponder {
                    uiView.becomeFirstResponder()
                }
            }
        } else if !isFocused && uiView.isFirstResponder {
            DispatchQueue.main.async {
                if !self.isFocused && uiView.isFirstResponder {
                    uiView.resignFirstResponder()
                }
            }
        }
    }

    final class Coordinator: NSObject, UITextViewDelegate {
        var parent: RichPasteTextViewRepresentable

        init(_ parent: RichPasteTextViewRepresentable) {
            self.parent = parent
        }

        func textViewDidBeginEditing(_ textView: UITextView) {
            if !parent.isFocused {
                DispatchQueue.main.async {
                    self.parent.isFocused = true
                }
            }
        }

        func textViewDidEndEditing(_ textView: UITextView) {
            if parent.isFocused {
                DispatchQueue.main.async {
                    self.parent.isFocused = false
                }
            }
        }

        func textViewDidChange(_ textView: UITextView) {
            let latest = textView.text ?? ""
            if parent.text != latest {
                parent.text = latest
            }
            recalculateHeight(textView)
        }

        func recalculateHeight(_ textView: UITextView) {
            let width = textView.bounds.width
            guard width > 0 else { return }
            let fit = textView.sizeThatFits(CGSize(width: width, height: .greatestFiniteMagnitude))
            let target = min(max(ceil(fit.height), 34), parent.maxHeight)
            let shouldScroll = fit.height > parent.maxHeight + 1
            if textView.isScrollEnabled != shouldScroll {
                textView.isScrollEnabled = shouldScroll
            }
            if abs(parent.measuredHeight - target) > 0.5 {
                DispatchQueue.main.async {
                    self.parent.measuredHeight = target
                }
            }
        }
    }
}
#endif
