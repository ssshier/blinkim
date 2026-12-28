import PhotosUI
import SwiftUI
import UniformTypeIdentifiers
#if canImport(UIKit)
import UIKit

public struct BlinkDocumentPicker: UIViewControllerRepresentable {
    let types: [UTType]
    let allowsMultiple: Bool
    let onPick: ([URL]) -> Void

    public init(types: [UTType] = [.item], allowsMultiple: Bool = true, onPick: @escaping ([URL]) -> Void) {
        self.types = types
        self.allowsMultiple = allowsMultiple
        self.onPick = onPick
    }

    public func makeCoordinator() -> Coordinator {
        Coordinator(onPick: onPick)
    }

    public func makeUIViewController(context: Context) -> UIDocumentPickerViewController {
        let picker = UIDocumentPickerViewController(forOpeningContentTypes: types, asCopy: false)
        picker.allowsMultipleSelection = allowsMultiple
        picker.delegate = context.coordinator
        return picker
    }

    public func updateUIViewController(_ uiViewController: UIDocumentPickerViewController, context: Context) {}

    public final class Coordinator: NSObject, UIDocumentPickerDelegate {
        let onPick: ([URL]) -> Void
        init(onPick: @escaping ([URL]) -> Void) { self.onPick = onPick }

        public func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
            onPick(urls)
        }
    }
}
#endif

private struct BlinkPickedMovieFile: Transferable {
    let url: URL
    static var transferRepresentation: some TransferRepresentation {
        FileRepresentation(importedContentType: .movie) { received in
            let ext = received.file.pathExtension.isEmpty ? "mov" : received.file.pathExtension
            let dst = FileManager.default.temporaryDirectory
                .appendingPathComponent("media_\(UUID().uuidString).\(ext)")
            try FileManager.default.copyItem(at: received.file, to: dst)
            return Self(url: dst)
        }
    }
}

private struct BlinkPickedImageFile: Transferable {
    let url: URL
    static var transferRepresentation: some TransferRepresentation {
        FileRepresentation(importedContentType: .image) { received in
            let ext = received.file.pathExtension.isEmpty ? "jpg" : received.file.pathExtension
            let dst = FileManager.default.temporaryDirectory
                .appendingPathComponent("media_\(UUID().uuidString).\(ext)")
            try FileManager.default.copyItem(at: received.file, to: dst)
            return Self(url: dst)
        }
    }
}

/// Loads a `PhotosPickerItem` into a temporary file. Videos and web-compatible images
/// (`.jpg`, `.jpeg`, `.png`, `.gif`, `.webp`) keep their original format; Apple-specific
/// image formats such as `.heic` / `.heif` are transcoded to high-quality `.jpg` so
/// Windows/Linux desktop clients can decode and display inline image previews.
public func loadBlinkPickedMediaURL(from item: PhotosPickerItem, prefix: String = "media") async -> URL? {
    let isMovie = item.supportedContentTypes.contains {
        $0.conforms(to: .movie) || $0.conforms(to: .audiovisualContent)
    }
    let preferredExt = item.supportedContentTypes
        .compactMap { $0.preferredFilenameExtension }
        .first ?? (isMovie ? "mov" : "jpg")

    if isMovie {
        if let movie = try? await item.loadTransferable(type: BlinkPickedMovieFile.self) {
            return renameTempPickedFile(movie.url, prefix: prefix, fallbackExt: preferredExt)
        }
    } else if let image = try? await item.loadTransferable(type: BlinkPickedImageFile.self) {
        let renamed = renameTempPickedFile(image.url, prefix: prefix, fallbackExt: preferredExt)
        return await transcodeImageOffMainIfNeeded(renamed, prefix: prefix)
    }

    guard let data = try? await item.loadTransferable(type: Data.self) else { return nil }
    let tmp = FileManager.default.temporaryDirectory
        .appendingPathComponent("\(prefix)_\(UUID().uuidString).\(preferredExt)")
    do {
        try data.write(to: tmp)
        return isMovie ? tmp : await transcodeImageOffMainIfNeeded(tmp, prefix: prefix)
    } catch {
        return nil
    }
}

private func transcodeImageOffMainIfNeeded(_ url: URL, prefix: String) async -> URL {
    let ext = url.pathExtension.lowercased()
    let crossPlatformExts: Set<String> = ["jpg", "jpeg", "png", "gif", "webp"]
    if crossPlatformExts.contains(ext) {
        return url
    }
    return await Task.detached(priority: .userInitiated) {
        transcodeImageIfNeeded(url, prefix: prefix)
    }.value
}

private func transcodeImageIfNeeded(_ url: URL, prefix: String) -> URL {
    let ext = url.pathExtension.lowercased()
    let crossPlatformExts: Set<String> = ["jpg", "jpeg", "png", "gif", "webp"]
    if crossPlatformExts.contains(ext) {
        return url
    }
    #if canImport(UIKit)
    if let data = try? Data(contentsOf: url),
       let image = UIImage(data: data),
       let jpeg = image.jpegData(compressionQuality: 0.90) {
        let dst = FileManager.default.temporaryDirectory
            .appendingPathComponent("\(prefix)_\(UUID().uuidString).jpg")
        if (try? jpeg.write(to: dst)) != nil {
            try? FileManager.default.removeItem(at: url)
            return dst
        }
    }
    #endif
    return url
}

private func renameTempPickedFile(_ url: URL, prefix: String, fallbackExt: String) -> URL {
    let ext = url.pathExtension.isEmpty ? fallbackExt : url.pathExtension
    let dst = FileManager.default.temporaryDirectory
        .appendingPathComponent("\(prefix)_\(UUID().uuidString).\(ext)")
    do {
        try FileManager.default.moveItem(at: url, to: dst)
        return dst
    } catch {
        return url
    }
}
