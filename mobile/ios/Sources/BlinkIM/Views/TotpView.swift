import SwiftUI
import UniformTypeIdentifiers

public struct TotpView: View {
    @EnvironmentObject private var vm: BlinkViewModel
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings

    @State private var searchText = ""
    @State private var showScanner = false
    @State private var showManualAdd = false
    @State private var showBackupSheet = false
    @State private var backupBatchUris = ""
    @State private var issuer = ""
    @State private var account = ""
    @State private var secret = ""
    @State private var note = ""
    @State private var entryToDelete: FfiTotpCodeView?
    @FocusState private var batchEditorFocused: Bool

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
            .scrollDismissesKeyboard(.interactively)
        }
        .navigationTitle(strings.totpTitle)
        .navigationBarTitleDisplayMode(.inline)
        .toolbarBackground(.hidden, for: .navigationBar)
        .onAppear {
            vm.hideTabBar = true
            vm.setTotpViewVisible(true)
        }
        .onDisappear {
            vm.setTotpViewVisible(false)
            vm.hideTabBar = false
        }
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button { showBackupSheet = true } label: {
                    Image(systemName: "arrow.down.doc")
                }
                .accessibilityLabel(strings.totpMigrationTitle)
            }
            if #available(iOS 26.0, *) {
                ToolbarSpacer(.fixed, placement: .topBarTrailing)
            }
            ToolbarItem(placement: .topBarTrailing) {
                Button { vm.syncTotpNow() } label: {
                    Image(systemName: "arrow.triangle.2.circlepath")
                }
                .accessibilityLabel(strings.totpSyncNow)
            }
        }
        .sheet(isPresented: $showBackupSheet) {
            totpBackupSheet
                .presentationDetents([.medium, .large])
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
        BlinkSheetScaffold(title: strings.totpMigrationTitle) {
            BlinkGlassCard(cornerRadius: 16, padding: 14) {
                VStack(alignment: .leading, spacing: 10) {
                    Text(strings.totpMigrationDesc)
                        .font(.system(size: BlinkType.meta))
                        .foregroundStyle(pal.onSurfaceVariant)
                    ZStack(alignment: .topLeading) {
                        if backupBatchUris.isEmpty {
                            Text(strings.totpBatchPlaceholder)
                                .font(.system(size: BlinkType.meta, design: .monospaced))
                                .foregroundStyle(pal.onSurfaceVariant.opacity(0.65))
                                .padding(.horizontal, 12)
                                .padding(.vertical, 12)
                                .allowsHitTesting(false)
                        }
                        TextEditor(text: $backupBatchUris)
                            .focused($batchEditorFocused)
                            .font(.system(size: BlinkType.meta, design: .monospaced))
                            .foregroundStyle(pal.onSurface)
                            .scrollContentBackground(.hidden)
                            #if os(iOS)
                            .textInputAutocapitalization(.never)
                            #endif
                            .autocorrectionDisabled()
                            .padding(.horizontal, 8)
                            .padding(.vertical, 6)
                    }
                    .frame(minHeight: 112, maxHeight: 168)
                    .background(
                        RoundedRectangle(cornerRadius: 12, style: .continuous)
                            .fill(pal.controlTrack)
                    )
                    .overlay(
                        RoundedRectangle(cornerRadius: 12, style: .continuous)
                            .strokeBorder(pal.outlineVariant, lineWidth: 0.5)
                    )
                    HStack(spacing: 10) {
                        Button {
                            vm.exportTotpUrisToClipboard()
                        } label: {
                            Label(strings.totpExportAll, systemImage: "doc.on.doc")
                        }
                        .buttonStyle(BlinkTonalButtonStyle(tint: pal.primary, fullWidth: true))
                        Button {
                            batchEditorFocused = false
                            vm.importTotpBatchText(backupBatchUris)
                            backupBatchUris = ""
                        } label: {
                            Text(strings.totpBatchImport)
                        }
                        .buttonStyle(BlinkPrimaryButtonStyle(fullWidth: true))
                        .disabled(backupBatchUris.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    }
                }
            }
        } footer: {
            Button(strings.actionClose) {
                batchEditorFocused = false
                showBackupSheet = false
            }
            .buttonStyle(BlinkTonalButtonStyle(fullWidth: true))
        }
        .toolbar {
            ToolbarItemGroup(placement: .keyboard) {
                Spacer()
                if batchEditorFocused {
                    Button {
                        batchEditorFocused = false
                    } label: {
                        Image(systemName: "keyboard.chevron.compact.down")
                    }
                    .accessibilityLabel(strings.actionClose)
                }
            }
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
                    .accessibilityLabel(strings.actionCopy)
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
