import SwiftUI
import UniformTypeIdentifiers

private enum TotpBackupTab: Int, CaseIterable, Identifiable {
    case export, `import`, migrate
    var id: Int { rawValue }
}

public struct TotpView: View {
    @EnvironmentObject private var vm: BlinkViewModel
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings

    @State private var searchText = ""
    @State private var showScanner = false
    @State private var showManualAdd = false
    @State private var showBackupSheet = false
    @State private var backupTab: TotpBackupTab = .export
    @State private var backupPass = ""
    @State private var backupConfirm = ""
    @State private var backupIncludeIdentity = false
    @State private var backupImportPass = ""
    @State private var backupBatchUris = ""
    @State private var exportedBackupURL: URL?
    @State private var showImportPicker = false
    @State private var issuer = ""
    @State private var account = ""
    @State private var secret = ""
    @State private var note = ""
    @State private var entryToDelete: FfiTotpCodeView?

    private var isZh: Bool {
        strings.totpTitle == "动态口令"
    }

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
                        }
                        .buttonStyle(BlinkPrimaryButtonStyle(fullWidth: true))

                        Button {
                            issuer = ""; account = ""; secret = ""; note = ""
                            showManualAdd = true
                        } label: {
                            Label(strings.totpAddManual, systemImage: "plus")
                        }
                        .buttonStyle(BlinkTonalButtonStyle(tint: pal.primary, fullWidth: true))
                    }

                    if filtered.isEmpty {
                        VStack(spacing: 8) {
                            Image(systemName: "key.fill")
                                .font(.system(size: 24))
                                .foregroundStyle(pal.primary.opacity(0.65))
                                .frame(width: 52, height: 52)
                                .background(Circle().fill(pal.tintSoft))
                            Text(strings.totpEmptyTitle)
                                .font(.system(size: BlinkType.body, weight: .semibold))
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
        .toolbarBackground(.hidden, for: .navigationBar)
        .onAppear { vm.hideTabBar = true }
        .onDisappear { vm.hideTabBar = false }
        .toolbar {
            ToolbarItemGroup(placement: .topBarTrailing) {
                Button { showBackupSheet = true } label: {
                    Image(systemName: "arrow.down.doc")
                }
                Button { vm.syncTotpNow() } label: {
                    Image(systemName: "arrow.triangle.2.circlepath")
                }
            }
        }
        .sheet(isPresented: $showBackupSheet) {
            totpBackupSheet
                .presentationDetents([.medium, .large])
        }
        .sheet(isPresented: $showImportPicker) {
            #if canImport(UIKit)
            BlinkDocumentPicker(types: [.data, .item], allowsMultiple: false) { urls in
                if let url = urls.first {
                    vm.importTotpBackupFile(url: url, passphrase: backupImportPass)
                    backupImportPass = ""
                }
            }
            #endif
        }
        .sheet(isPresented: $showScanner) {
            #if canImport(UIKit)
            BlinkQrScannerSheet(title: strings.totpAddScan) { code in
                vm.addTotpFromUri(code)
            }
            #endif
        }
        .sheet(isPresented: $showManualAdd) {
            BlinkSheetScaffold(title: strings.totpAddManual) {
                BlinkGlassCard(cornerRadius: 16, padding: 14) {
                    VStack(alignment: .leading, spacing: 10) {
                        fieldRow(strings.totpIssuerLabel) {
                            BlinkTextField(strings.totpIssuerLabel, text: $issuer)
                        }
                        fieldRow(strings.totpAccountLabel) {
                            BlinkTextField(strings.totpAccountLabel, text: $account)
                        }
                        fieldRow(strings.totpSecretLabel) {
                            BlinkTextField(strings.totpSecretLabel, text: $secret, systemImage: "key", monospaced: true)
                        }
                        fieldRow(strings.totpNoteLabel) {
                            BlinkTextField(strings.totpNoteLabel, text: $note)
                        }
                    }
                }
            } footer: {
                Button(strings.actionCancel) { showManualAdd = false }
                    .buttonStyle(BlinkTonalButtonStyle(fullWidth: true))
                Button(strings.actionSave) {
                    vm.addTotpManual(issuer: issuer, account: account, secret: secret, note: note)
                    showManualAdd = false
                }
                .buttonStyle(BlinkPrimaryButtonStyle(fullWidth: true))
                .disabled(secret.trimmingCharacters(in: .whitespaces).isEmpty)
            }
            .presentationDetents([.height(470), .large])
        }
        .sheet(item: $entryToDelete) { e in
            BlinkSheetScaffold(title: strings.totpDeleteTitle, subtitle: e.issuer.isEmpty ? e.account : "\(e.issuer) · \(e.account)") {
                EmptyView()
            } footer: {
                Button(strings.actionCancel) { entryToDelete = nil }
                    .buttonStyle(BlinkTonalButtonStyle(fullWidth: true))
                Button(strings.actionDelete) {
                    vm.deleteTotp(id: e.id)
                    entryToDelete = nil
                }
                .buttonStyle(BlinkDestructiveButtonStyle(fullWidth: true))
            }
            .presentationDetents([.height(210)])
        }
        .onAppear {
            #if DEBUG
            if ProcessInfo.processInfo.environment["BLINK_SHEET"] == "totpmanual" {
                showManualAdd = true
            }
            if ProcessInfo.processInfo.environment["BLINK_SHEET"] == "totpbackup" {
                showBackupSheet = true
            }
            #endif
        }
    }

    private var totpBackupSheet: some View {
        BlinkSheetScaffold(title: isZh ? "加密备份与迁移" : "Backup & Migration") {
            BlinkSegmentedControl(
                options: [
                    BlinkSegmentedOption(TotpBackupTab.export, label: isZh ? "导出" : "Export"),
                    BlinkSegmentedOption(TotpBackupTab.import, label: isZh ? "导入" : "Import"),
                    BlinkSegmentedOption(TotpBackupTab.migrate, label: isZh ? "迁移" : "Migrate")
                ],
                selection: $backupTab
            )

            BlinkGlassCard(cornerRadius: 16, padding: 14) {
                VStack(alignment: .leading, spacing: 10) {
                    switch backupTab {
                    case .export:
                        Text(isZh ? "使用至少 8 位口令导出加密的 .blinkbackup 文件。" : "Export an encrypted .blinkbackup file with a passphrase (8+ chars).")
                            .font(.system(size: BlinkType.meta))
                            .foregroundStyle(pal.onSurfaceVariant)
                        BlinkTextField(isZh ? "备份口令" : "Passphrase", text: $backupPass, systemImage: "lock")
                        BlinkTextField(isZh ? "确认口令" : "Confirm passphrase", text: $backupConfirm, systemImage: "lock")
                        Toggle(isOn: $backupIncludeIdentity) {
                            Text(isZh ? "包含本机身份密钥" : "Include device identity key")
                                .font(.system(size: BlinkType.ui, weight: .medium))
                                .foregroundStyle(pal.onSurface)
                        }
                        .tint(pal.primary)
                        if let url = exportedBackupURL {
                            ShareLink(item: url) {
                                Label(isZh ? "分享 / 保存备份文件" : "Share / Save Backup File", systemImage: "square.and.arrow.up")
                            }
                            .buttonStyle(BlinkTonalButtonStyle(tint: pal.primary, fullWidth: true))
                        }
                        Button {
                            guard backupPass.count >= 8 else {
                                vm.showToast(isZh ? "口令至少 8 位" : "Passphrase must be 8+ chars")
                                return
                            }
                            guard backupPass == backupConfirm else {
                                vm.showToast(isZh ? "两次口令不一致" : "Passphrases do not match")
                                return
                            }
                            exportedBackupURL = vm.exportTotpBackupURL(
                                passphrase: backupPass,
                                includeIdentity: backupIncludeIdentity
                            )
                        } label: {
                            Label(isZh ? "生成加密备份" : "Generate Encrypted Backup", systemImage: "arrow.down.circle")
                        }
                        .buttonStyle(BlinkPrimaryButtonStyle(fullWidth: true))

                    case .import:
                        Text(isZh ? "输入备份口令并选择 .blinkbackup 文件导入。" : "Enter passphrase and choose a .blinkbackup file to import.")
                            .font(.system(size: BlinkType.meta))
                            .foregroundStyle(pal.onSurfaceVariant)
                        BlinkTextField(isZh ? "备份口令" : "Passphrase", text: $backupImportPass, systemImage: "lock")
                        Button {
                            guard !backupImportPass.isEmpty else {
                                vm.showToast(isZh ? "请输入备份口令" : "Enter passphrase")
                                return
                            }
                            showImportPicker = true
                        } label: {
                            Label(isZh ? "选择备份文件导入" : "Choose Backup File", systemImage: "folder")
                        }
                        .buttonStyle(BlinkPrimaryButtonStyle(fullWidth: true))

                    case .migrate:
                        Text(isZh ? "粘贴 otpauth:// 或 Google Authenticator 迁移链接批量导入，或一键复制全部 URI。" : "Paste otpauth:// or Google Authenticator migration URIs to batch import, or copy all exported URIs.")
                            .font(.system(size: BlinkType.meta))
                            .foregroundStyle(pal.onSurfaceVariant)
                        BlinkTextField(isZh ? "otpauth:// 或 otpauth-migration://..." : "otpauth:// or otpauth-migration://...", text: $backupBatchUris, systemImage: "link", monospaced: true)
                        HStack(spacing: 10) {
                            Button {
                                vm.exportTotpUrisToClipboard()
                            } label: {
                                Label(isZh ? "导出全部" : "Export All", systemImage: "doc.on.doc")
                            }
                            .buttonStyle(BlinkTonalButtonStyle(tint: pal.primary, fullWidth: true))
                            Button {
                                vm.importTotpBatchText(backupBatchUris)
                                backupBatchUris = ""
                            } label: {
                                Text(isZh ? "批量导入" : "Import")
                            }
                            .buttonStyle(BlinkPrimaryButtonStyle(fullWidth: true))
                            .disabled(backupBatchUris.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                        }
                    }
                }
            }
        } footer: {
            Button(strings.actionClose) {
                backupPass = ""
                backupConfirm = ""
                backupImportPass = ""
                exportedBackupURL = nil
                showBackupSheet = false
            }
            .buttonStyle(BlinkTonalButtonStyle(fullWidth: true))
        }
    }

    private func fieldRow<F: View>(_ label: String, @ViewBuilder field: () -> F) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(label)
                .font(.system(size: 11.5, weight: .semibold))
                .foregroundStyle(pal.onSurfaceVariant)
            field()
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
