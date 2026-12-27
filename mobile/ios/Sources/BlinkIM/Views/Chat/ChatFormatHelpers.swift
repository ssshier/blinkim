import Foundation

public func blinkClipStats(_ text: String) -> (lines: Int, chars: Int) {
    let chars = text.count
    let lines = text.isEmpty ? 0 : text.reduce(1) { $0 + ($1 == "\n" ? 1 : 0) }
    return (lines, chars)
}

public func blinkFormatClipMeta(_ text: String, linesUnit: String, charsUnit: String) -> String {
    let (lines, chars) = blinkClipStats(text)
    return lines > 1 ? "\(lines) \(linesUnit) · \(chars) \(charsUnit)" : "\(chars) \(charsUnit)"
}

public func blinkFormatEta(_ secs: Int64) -> String {
    if secs >= 3600 {
        return "\(secs / 3600)h \((secs % 3600) / 60)m"
    } else if secs >= 60 {
        let m = secs / 60
        let s = secs % 60
        return String(format: "%dm %02ds", m, s)
    } else {
        return "\(max(1, secs))s"
    }
}

public func blinkFileExtBadge(_ fileName: String) -> String {
    let ext = (fileName as NSString).pathExtension.trimmingCharacters(in: .whitespacesAndNewlines).uppercased()
    if ext.isEmpty { return "FILE" }
    return ext.count > 4 ? String(ext.prefix(4)) : ext
}

public func blinkFormatHlcTime(_ hlcTs: UInt64) -> String {
    guard hlcTs != 0 else { return "" }
    let millis = Double(hlcTs >> 16)
    guard millis > 0 else { return "" }
    let formatter = DateFormatter()
    formatter.dateFormat = "HH:mm"
    return formatter.string(from: Date(timeIntervalSince1970: millis / 1000.0))
}

public func blinkFileIconName(_ fileName: String) -> String {
    switch (fileName as NSString).pathExtension.lowercased() {
    case "zip", "tar", "gz", "tgz", "bz2", "xz", "7z", "rar", "dmg", "iso":
        return "doc.zipper"
    case "rs", "js", "mjs", "ts", "tsx", "jsx", "py", "go", "java", "kt", "swift",
         "c", "cc", "cpp", "h", "hpp", "json", "toml", "yaml", "yml", "xml",
         "html", "css", "sql", "sh", "zsh":
        return "chevron.left.forwardslash.chevron.right"
    case "txt", "md", "pdf", "doc", "docx", "csv", "log", "rtf", "ftl":
        return "doc.text"
    default:
        return "doc"
    }
}
