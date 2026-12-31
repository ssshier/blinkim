import Foundation
import UniformTypeIdentifiers
#if canImport(UIKit)
import UIKit
#endif

struct LoadedSharePayload {
    let batchId: String
    let items: [BlinkShareItemMeta]
    let textContent: String?

    var isEmpty: Bool {
        items.isEmpty && (textContent?.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ?? true)
    }
}

enum ShareAttachmentLoader {
    static func extract(from extensionItems: [NSExtensionItem], batchId: String) async -> LoadedSharePayload {
        BlinkShareQueue.pruneStaleBatches()
        let filesDir = BlinkShareQueue.filesDirectory(batchId: batchId)
        var items: [BlinkShareItemMeta] = []
        var textParts: [String] = []
        var usedNames: Set<String> = []

        let providers = extensionItems.flatMap { $0.attachments ?? [] }
        for provider in providers.prefix(BlinkShareConstants.maxSharedFiles) {
            if let meta = await extractFileOrMedia(provider: provider, filesDir: filesDir, usedNames: &usedNames) {
                items.append(meta)
                continue
            }
            if let urlString = await extractWebURL(provider: provider) {
                textParts.append(urlString)
                continue
            }
            if let text = await extractPlainText(provider: provider) {
                textParts.append(text)
            }
        }

        let joinedText = textParts
            .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
            .filter { !$0.isEmpty }
            .joined(separator: "\n")

        return LoadedSharePayload(
            batchId: batchId,
            items: items,
            textContent: joinedText.isEmpty ? nil : joinedText
        )
    }

    private static func extractFileOrMedia(
        provider: NSItemProvider,
        filesDir: URL,
        usedNames: inout Set<String>
    ) async -> BlinkShareItemMeta? {
        if provider.hasItemConformingToTypeIdentifier(UTType.movie.identifier) {
            if let meta = await stageFileRepresentation(
                provider: provider,
                typeId: UTType.movie.identifier,
                kind: .video,
                fallbackExt: "mp4",
                filesDir: filesDir,
                usedNames: &usedNames
            ) {
                return meta
            }
        }
        if provider.hasItemConformingToTypeIdentifier(UTType.image.identifier) {
            if let meta = await stageFileRepresentation(
                provider: provider,
                typeId: UTType.image.identifier,
                kind: .image,
                fallbackExt: "jpg",
                filesDir: filesDir,
                usedNames: &usedNames
            ) {
                return meta
            }
            #if canImport(UIKit)
            if let img = await loadUIImage(provider: provider), let data = img.jpegData(compressionQuality: 0.92) {
                let name = uniqueName(
                    BlinkShareQueue.sanitizeFileName(provider.suggestedName ?? "photo.jpg", fallbackExtension: "jpg"),
                    defaultExt: "jpg",
                    usedNames: &usedNames
                )
                let dst = filesDir.appendingPathComponent(name)
                if (try? data.write(to: dst, options: .atomic)) != nil {
                    return BlinkShareItemMeta(fileName: name, byteSize: UInt64(data.count), kind: .image)
                }
            }
            #endif
        }
        if provider.hasItemConformingToTypeIdentifier(UTType.fileURL.identifier) {
            if let url = await loadItemURL(provider: provider, typeId: UTType.fileURL.identifier), url.isFileURL {
                let kind = classifyKind(for: url)
                return stageFile(from: url, kind: kind, fallbackExt: "bin", filesDir: filesDir, usedNames: &usedNames)
            }
        }
        if provider.hasItemConformingToTypeIdentifier(UTType.data.identifier),
           !provider.hasItemConformingToTypeIdentifier(UTType.plainText.identifier),
           !provider.hasItemConformingToTypeIdentifier(UTType.url.identifier) {
            if let meta = await stageFileRepresentation(
                provider: provider,
                typeId: UTType.data.identifier,
                kind: nil,
                fallbackExt: "bin",
                filesDir: filesDir,
                usedNames: &usedNames
            ) {
                return meta
            }
        }
        return nil
    }

    private static func extractWebURL(provider: NSItemProvider) async -> String? {
        guard provider.hasItemConformingToTypeIdentifier(UTType.url.identifier) else { return nil }
        guard let url = await loadItemURL(provider: provider, typeId: UTType.url.identifier), !url.isFileURL else {
            return nil
        }
        return url.absoluteString
    }

    private static func extractPlainText(provider: NSItemProvider) async -> String? {
        guard provider.hasItemConformingToTypeIdentifier(UTType.plainText.identifier) else { return nil }
        return await withCheckedContinuation { continuation in
            provider.loadItem(forTypeIdentifier: UTType.plainText.identifier, options: nil) { item, _ in
                if let text = item as? String {
                    continuation.resume(returning: text)
                } else if let data = item as? Data, let text = String(data: data, encoding: .utf8) {
                    continuation.resume(returning: text)
                } else {
                    continuation.resume(returning: nil)
                }
            }
        }
    }

    /// Copies the system-provided temporary file directly into `filesDir` inside the
    /// `loadFileRepresentation` callback (single copy, preserves original filename).
    private static func stageFileRepresentation(
        provider: NSItemProvider,
        typeId: String,
        kind: BlinkShareItemKind?,
        fallbackExt: String,
        filesDir: URL,
        usedNames: inout Set<String>
    ) async -> BlinkShareItemMeta? {
        let existingNames = usedNames
        let result: (BlinkShareItemMeta, String)? = await withCheckedContinuation { continuation in
            provider.loadFileRepresentation(forTypeIdentifier: typeId) { url, _ in
                guard let url else {
                    continuation.resume(returning: nil)
                    return
                }
                var localUsed = existingNames
                let clean = BlinkShareQueue.sanitizeFileName(url.lastPathComponent, fallbackExtension: fallbackExt)
                let name = uniqueName(clean, defaultExt: fallbackExt, usedNames: &localUsed)
                let dst = filesDir.appendingPathComponent(name)
                do {
                    if FileManager.default.fileExists(atPath: dst.path) {
                        try FileManager.default.removeItem(at: dst)
                    }
                    try FileManager.default.copyItem(at: url, to: dst)
                    let attrs = try? FileManager.default.attributesOfItem(atPath: dst.path)
                    let size = (attrs?[.size] as? NSNumber)?.uint64Value ?? 0
                    let resolvedKind = kind ?? classifyKind(for: url)
                    continuation.resume(returning: (BlinkShareItemMeta(fileName: name, byteSize: size, kind: resolvedKind), name))
                } catch {
                    continuation.resume(returning: nil)
                }
            }
        }
        if let (meta, name) = result {
            usedNames.insert(name)
            return meta
        }
        return nil
    }

    private static func loadItemURL(provider: NSItemProvider, typeId: String) async -> URL? {
        await withCheckedContinuation { continuation in
            provider.loadItem(forTypeIdentifier: typeId, options: nil) { item, _ in
                if let url = item as? URL {
                    continuation.resume(returning: url)
                } else if let data = item as? Data, let url = URL(dataRepresentation: data, relativeTo: nil) {
                    continuation.resume(returning: url)
                } else if let str = item as? String, let url = URL(string: str) {
                    continuation.resume(returning: url)
                } else {
                    continuation.resume(returning: nil)
                }
            }
        }
    }

    #if canImport(UIKit)
    private static func loadUIImage(provider: NSItemProvider) async -> UIImage? {
        await withCheckedContinuation { continuation in
            provider.loadObject(ofClass: UIImage.self) { object, _ in
                continuation.resume(returning: object as? UIImage)
            }
        }
    }
    #endif

    private static func stageFile(
        from sourceURL: URL,
        kind: BlinkShareItemKind,
        fallbackExt: String,
        filesDir: URL,
        usedNames: inout Set<String>
    ) -> BlinkShareItemMeta? {
        let accessed = sourceURL.startAccessingSecurityScopedResource()
        defer {
            if accessed { sourceURL.stopAccessingSecurityScopedResource() }
        }
        let clean = BlinkShareQueue.sanitizeFileName(sourceURL.lastPathComponent, fallbackExtension: fallbackExt)
        let name = uniqueName(clean, defaultExt: fallbackExt, usedNames: &usedNames)
        let dst = filesDir.appendingPathComponent(name)
        do {
            if FileManager.default.fileExists(atPath: dst.path) {
                try FileManager.default.removeItem(at: dst)
            }
            try FileManager.default.copyItem(at: sourceURL, to: dst)
            let attrs = try? FileManager.default.attributesOfItem(atPath: dst.path)
            let size = (attrs?[.size] as? NSNumber)?.uint64Value ?? 0
            return BlinkShareItemMeta(fileName: name, byteSize: size, kind: kind)
        } catch {
            return nil
        }
    }

    private static func uniqueName(_ raw: String, defaultExt: String, usedNames: inout Set<String>) -> String {
        var candidate = raw
        if (candidate as NSString).pathExtension.isEmpty {
            candidate += ".\(defaultExt)"
        }
        if !usedNames.contains(candidate) {
            usedNames.insert(candidate)
            return candidate
        }
        let stem = (candidate as NSString).deletingPathExtension
        let ext = (candidate as NSString).pathExtension
        var index = 2
        while true {
            let next = ext.isEmpty ? "\(stem)-\(index)" : "\(stem)-\(index).\(ext)"
            if !usedNames.contains(next) {
                usedNames.insert(next)
                return next
            }
            index += 1
        }
    }

    private static func classifyKind(for url: URL) -> BlinkShareItemKind {
        let ext = url.pathExtension.lowercased()
        if ["jpg", "jpeg", "png", "heic", "heif", "webp", "gif", "tiff"].contains(ext) { return .image }
        if ["mp4", "mov", "m4v", "mkv", "avi", "webm"].contains(ext) { return .video }
        return .file
    }
}
