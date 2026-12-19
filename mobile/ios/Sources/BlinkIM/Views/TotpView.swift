import SwiftUI

public struct TotpView: View {
    @EnvironmentObject private var vm: BlinkViewModel
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings

    @State private var searchText = ""
    @State private var showScanner = false
    @State private var showManualAdd = false
    @State private var issuer = ""
    @State private var account = ""
    @State private var secret = ""
    @State private var note = ""
    @State private var entryToDelete: FfiTotpCodeView?

    public init() {}

    private var filtered: [FfiTotpCodeView] {
        let q = searchText.trimmingCharacters(in: .whitespaces)
        if q.isEmpty { return vm.totpCodes }
        return vm.totpCodes.filter {
            $0.issuer.localizedCaseInsensitiveContains(q)
                || $0.account.localizedCaseInsensitiveContains(q)
                || $0.note.localizedCaseInsensitiveContains(q)
        }
    }

    public var body: some View {
        BlinkBackdrop {
            ScrollView {
                VStack(spacing: 12) {
                    BlinkSearchField(strings.totpSearchPlaceholder, text: $searchText)

                    HStack(spacing: 10) {
                        Button { showScanner = true } label: {
                            Label(strings.totpAddScan, systemImage: "qrcode.viewfinder")
                                .frame(maxWidth: .infinity)
                        }
                        .buttonStyle(BlinkPrimaryButtonStyle())

                        Button {
                            issuer = ""; account = ""; secret = ""; note = ""
                            showManualAdd = true
                        } label: {
                            Label(strings.totpAddManual, systemImage: "plus")
                                .frame(maxWidth: .infinity)
                        }
                        .buttonStyle(BlinkTonalButtonStyle(tint: pal.primary))
                    }

                    if filtered.isEmpty {
                        VStack(spacing: 8) {
                            Image(systemName: "key.fill")
                                .font(.system(size: 24))
                                .foregroundStyle(pal.primary.opacity(0.65))
                                .frame(width: 52, height: 52)
                                .background(Circle().fill(pal.tintSoft))
                            Text(strings.totpEmptyTitle)
                                .font(.system(size: 14.5, weight: .semibold))
                                .foregroundStyle(pal.onSurface)
                            Text(strings.totpEmptyDesc)
                                .font(.system(size: 12))
                                .foregroundStyle(pal.onSurfaceVariant)
                                .multilineTextAlignment(.center)
                        }
                        .padding(.vertical, 36)
                    } else {
                        ForEach(filtered, id: \.id) { item in
                            totpCard(item)
                        }
                    }
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 10)
            }
        }
        .navigationTitle(strings.totpTitle)
        .navigationBarTitleDisplayMode(.inline)
        .onAppear { vm.hideTabBar = true }
        .onDisappear { vm.hideTabBar = false }
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button { vm.syncTotpNow() } label: {
                    Image(systemName: "arrow.triangle.2.circlepath")
                }
            }
        }
        .sheet(isPresented: $showScanner) {
            #if canImport(UIKit)
            BlinkQrScannerSheet(title: strings.totpAddScan) { code in
                vm.addTotpFromUri(code)
            }
            #endif
        }
        .sheet(isPresented: $showManualAdd) {
            NavigationStack {
                Form {
                    TextField(strings.totpIssuerLabel, text: $issuer)
                    TextField(strings.totpAccountLabel, text: $account)
                    TextField(strings.totpSecretLabel, text: $secret)
                        .textInputAutocapitalization(.characters)
                        .autocorrectionDisabled()
                    TextField(strings.totpNoteLabel, text: $note)
                }
                .navigationTitle(strings.totpAddManual)
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) {
                        Button(strings.actionCancel) { showManualAdd = false }
                    }
                    ToolbarItem(placement: .confirmationAction) {
                        Button(strings.actionSave) {
                            vm.addTotpManual(issuer: issuer, account: account, secret: secret, note: note)
                            showManualAdd = false
                        }
                        .disabled(secret.trimmingCharacters(in: .whitespaces).isEmpty)
                    }
                }
            }
        }
        .confirmationDialog(
            strings.totpDeleteTitle,
            isPresented: Binding(get: { entryToDelete != nil }, set: { if !$0 { entryToDelete = nil } }),
            titleVisibility: .visible
        ) {
            Button(strings.actionDelete, role: .destructive) {
                if let e = entryToDelete { vm.deleteTotp(id: e.id) }
                entryToDelete = nil
            }
            Button(strings.actionCancel, role: .cancel) { entryToDelete = nil }
        }
    }

    private func totpCard(_ item: FfiTotpCodeView) -> some View {
        let lowTime = item.remainingSecs <= 5
        let ringColor = lowTime ? pal.warning : pal.primary
        let pct = item.period > 0 ? Double(item.remainingSecs) / Double(item.period) : 1.0
        let formattedCode: String = {
            let c = item.code
            if c.count == 6 {
                let mid = c.index(c.startIndex, offsetBy: 3)
                return "\(c[..<mid]) \(c[mid...])"
            }
            return c
        }()

        return BlinkGlassCard(cornerRadius: 16, padding: 14) {
            VStack(spacing: 8) {
                HStack(spacing: 10) {
                    Text(String((item.issuer.isEmpty ? item.account : item.issuer).prefix(1)).uppercased())
                        .font(.system(size: 16, weight: .bold))
                        .foregroundStyle(pal.primary)
                        .frame(width: 38, height: 38)
                        .background(Circle().fill(pal.tintSoft))
                    VStack(alignment: .leading, spacing: 2) {
                        Text(item.issuer.isEmpty ? item.account : item.issuer)
                            .font(.system(size: 14, weight: .semibold))
                            .foregroundStyle(pal.onSurface)
                        if !item.account.isEmpty {
                            Text(item.account)
                                .font(.system(size: 11.5))
                                .foregroundStyle(pal.onSurfaceVariant)
                        }
                    }
                    Spacer()
                    ZStack {
                        Circle()
                            .stroke(pal.controlTrack, lineWidth: 3)
                        Circle()
                            .trim(from: 0, to: pct)
                            .stroke(ringColor, style: StrokeStyle(lineWidth: 3, lineCap: .round))
                            .rotationEffect(.degrees(-90))
                        Text(String(item.remainingSecs))
                            .font(.system(size: 10.5, weight: .semibold, design: .monospaced))
                            .foregroundStyle(ringColor)
                    }
                    .frame(width: 32, height: 32)
                }

                HStack {
                    Button {
                        vm.copySensitiveTotpCode(item.code)
                    } label: {
                        Text(formattedCode)
                            .font(.system(size: 28, weight: .bold, design: .monospaced))
                            .foregroundStyle(lowTime ? pal.warning : pal.onSurface)
                    }
                    .buttonStyle(.plain)
                    Spacer()
                    Button {
                        vm.copySensitiveTotpCode(item.code)
                    } label: {
                        Image(systemName: "doc.on.doc")
                            .foregroundStyle(pal.primary)
                    }
                    .buttonStyle(.plain)
                }
            }
        }
        .contextMenu {
            Button {
                vm.togglePinTotp(item)
            } label: {
                Label(item.pinned ? strings.unpinAction : strings.pinAction, systemImage: item.pinned ? "pin.slash" : "pin")
            }
            Button(role: .destructive) {
                entryToDelete = item
            } label: {
                Label(strings.actionDelete, systemImage: "trash")
            }
        }
    }
}
