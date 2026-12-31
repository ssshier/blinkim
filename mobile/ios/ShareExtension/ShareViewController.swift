import SwiftUI
import UIKit

final class ShareViewController: UIViewController {
    private var didClose = false

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .clear

        let items = (extensionContext?.inputItems as? [NSExtensionItem]) ?? []
        let rootView = ShareExtensionView(
            extensionItems: items,
            onOpenHostApp: { [weak self] url in
                self?.openHostApp(url: url)
            },
            onCancel: { [weak self] in
                self?.closeExtension()
            }
        )

        let host = UIHostingController(rootView: rootView)
        host.view.backgroundColor = .clear
        host.view.translatesAutoresizingMaskIntoConstraints = false
        addChild(host)
        view.addSubview(host.view)
        NSLayoutConstraint.activate([
            host.view.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            host.view.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            host.view.topAnchor.constraint(equalTo: view.topAnchor),
            host.view.bottomAnchor.constraint(equalTo: view.bottomAnchor)
        ])
        host.didMove(toParent: self)
    }

    private func openHostApp(url: URL) {
        var responder: UIResponder? = self
        while let current = responder {
            if let app = current as? UIApplication {
                app.open(url, options: [:]) { [weak self] _ in
                    self?.closeExtension()
                }
                return
            }
            responder = current.next
        }
        extensionContext?.open(url) { [weak self] _ in
            self?.closeExtension()
        }
    }

    private func closeExtension() {
        DispatchQueue.main.async { [weak self] in
            guard let self, !self.didClose else { return }
            self.didClose = true
            self.extensionContext?.completeRequest(returningItems: nil, completionHandler: nil)
        }
    }
}
