import SwiftUI
import UniformTypeIdentifiers

public struct AppBackupSheet: View {
    @EnvironmentObject private var vm: BlinkViewModel
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings
    @Environment(\.dismiss) private var dismiss

    private enum Mode: Hashable { case export, restore }
    private enum PassField: Hashable { case exportPass, exportConfirm, restorePass }

    @State private var mode: Mode = .export
    @State private var exportPass = ""
    @State private var exportConfirm = ""
    @State private var includeIdentity = true
    @State private var includeBlobs = true
    @State private var includeClipboard = true
    @State private var exportedURL: URL?

    @State private var restorePass = ""
    @State private var pickedFileURL: URL?
    @State private var showFilePicker = false
    @State private var showReplaceConfirm = false
    @State private var localError: String?
    @FocusState private var focusedField: PassField?

    public init() {}

    public var body: some View {
        NavigationStack {
            BlinkBackdrop {
                ScrollView {
                    VStack(alignment: .leading, spacing: 14) {
                        if vm.appBackupStore.restartRequired {
                            restartBanner
                        }

                        BlinkSegmentedControl(
                            options: [
                                BlinkSegmentedOption(.export, label: strings.appBackupTabExport, systemImage: "arrow.up.doc"),
                                BlinkSegmentedOption(.restore, label: strings.appBackupTabRestore, systemImage: "arrow.down.doc")
                            ],
                            selection: $mode
                        )
                        .onChange(of: mode) { _, _ in
                            focusedField = nil
                            localError = nil
                            vm.appBackupStore.errorMessage = nil
                        }

                        if mode == .export {
                            exportSection
                        } else {
                            restoreSection
                        }

                        if let err = localError ?? vm.appBackupStore.errorMessage {
                            Text(err)
                                .font(.system(size: 12.5))
                                .foregroundStyle(pal.error)
                                .padding(.horizontal, 4)
                        }
                    }
                    .padding(16)
                }
                .scrollDismissesKeyboard(.interactively)
            }
            .navigationTitle(strings.appBackupTitle)
            .navigationBarTitleDisplayMode(.inline)
            .toolbarBackground(.hidden, for: .navigationBar)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(strings.actionClose) { closeAndCleanup() }
                }
            }
        }
        .sheet(isPresented: $showFilePicker) {
            #if canImport(UIKit)
            BlinkDocumentPicker(types: [.data, .item], allowsMultiple: false) { urls in
                guard let url = urls.first else { return }
                pickedFileURL = url
                localError = nil
                if validateAppBackupPassphrase(restorePass) == nil {
                    Task {
                        await vm.appBackupStore.inspectBackup(url: url, passphrase: restorePass)
                    }
                }
            }
            #endif
        }
        .confirmationDialog(
            strings.appBackupReplaceTitle,
            isPresented: $showReplaceConfirm,
            titleVisibility: .visible
        ) {
            Button(strings.appBackupReplaceConfirm, role: .destructive) {
                Task {
                    let ok = await vm.appBackupStore.replaceIdentityWithInspectedBackup(passphrase: restorePass)
                    if ok { clearSensitiveFields() }
                }
            }
            Button(strings.actionCancel, role: .cancel) {}
        } message: {
            Text(strings.appBackupReplaceWarning)
        }
        .onDisappear {
            clearSensitiveFields()
            vm.appBackupStore.clearInspection()
        }
    }

    private var restartBanner: some View {
        BlinkGlassCard {
            HStack(spacing: 10) {
                Image(systemName: "arrow.clockwise.circle.fill")
                    .font(.system(size: 20))
                    .foregroundStyle(pal.warning)
                Text(strings.appBackupRestartNotice)
                    .font(.system(size: 13, weight: .medium))
                    .foregroundStyle(pal.onSurface)
            }
        }
    }

    private var exportSection: some View {
        BlinkGlassCard {
            VStack(alignment: .leading, spacing: 12) {
                Text(strings.appBackupExportDesc)
                    .font(.system(size: 12.5))
                    .foregroundStyle(pal.onSurfaceVariant)

                secureField(strings.appBackupPassphrase, text: $exportPass)
                    .focused($focusedField, equals: .exportPass)
                    .submitLabel(.next)
                    .onSubmit { focusedField = .exportConfirm }
                secureField(strings.appBackupPassphraseConfirm, text: $exportConfirm)
                    .focused($focusedField, equals: .exportConfirm)
                    .submitLabel(.done)
                    .onSubmit { focusedField = nil }

                Toggle(strings.appBackupIncludeIdentity, isOn: $includeIdentity)
                    .font(.system(size: 13))
                    .tint(pal.primary)
                Toggle(strings.appBackupIncludeBlobs, isOn: $includeBlobs)
                    .font(.system(size: 13))
                    .tint(pal.primary)
                Toggle(strings.appBackupIncludeClipboard, isOn: $includeClipboard)
                    .font(.system(size: 13))
                    .tint(pal.primary)

                Button {
                    focusedField = nil
                    if let err = validateAppBackupPassphrase(exportPass, confirm: exportConfirm) {
                        localError = err == .tooShort ? strings.appBackupPassphraseShort : strings.appBackupPassphraseMismatch
                        return
                    }
                    localError = nil
                    Task {
                        if let url = await vm.appBackupStore.exportBackupURL(
                            passphrase: exportPass,
                            includeIdentity: includeIdentity,
                            includeBlobs: includeBlobs,
                            includeClipboard: includeClipboard
                        ) {
                            exportedURL = url
                            exportPass = ""
                            exportConfirm = ""
                        }
                    }
                } label: {
                    if vm.appBackupStore.isProcessing {
                        ProgressView().frame(maxWidth: .infinity)
                    } else {
                        Label(strings.appBackupExportBtn, systemImage: "lock.doc")
                            .frame(maxWidth: .infinity)
                    }
                }
                .buttonStyle(BlinkTonalButtonStyle(tint: pal.primary))
                .disabled(vm.appBackupStore.isProcessing)

                if let url = exportedURL {
                    ShareLink(item: url) {
                        Label(strings.appBackupShareFile, systemImage: "square.and.arrow.up")
                            .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(BlinkTonalButtonStyle(tint: pal.success))
                }
            }
        }
    }

    private var restoreSection: some View {
        BlinkGlassCard {
            VStack(alignment: .leading, spacing: 12) {
                Text(strings.appBackupRestoreDesc)
                    .font(.system(size: 12.5))
                    .foregroundStyle(pal.onSurfaceVariant)

                secureField(strings.appBackupPassphrase, text: $restorePass)
                    .focused($focusedField, equals: .restorePass)
                    .submitLabel(.done)
                    .onSubmit { focusedField = nil }

                Button {
                    focusedField = nil
                    if validateAppBackupPassphrase(restorePass) != nil {
                        localError = strings.appBackupPassphraseShort
                        return
                    }
                    localError = nil
                    showFilePicker = true
                } label: {
                    Label(strings.appBackupPickFile, systemImage: "folder")
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(BlinkTonalButtonStyle(tint: pal.primary))
                .disabled(vm.appBackupStore.isProcessing)

                if let fileName = vm.appBackupStore.inspectedFileName ?? pickedFileURL?.lastPathComponent {
                    HStack(spacing: 8) {
                        Text(fileName)
                            .font(.system(size: 12, design: .monospaced))
                            .foregroundStyle(pal.onSurfaceVariant)
                            .lineLimit(1)
                            .truncationMode(.middle)
                        Spacer()
                        if vm.appBackupStore.inspectedSummary == nil, vm.appBackupStore.inspectedFileName != nil {
                            Button(strings.appBackupRetryInspectBtn) {
                                if validateAppBackupPassphrase(restorePass) != nil {
                                    localError = strings.appBackupPassphraseShort
                                    return
                                }
                                localError = nil
                                Task {
                                    await vm.appBackupStore.retryInspect(passphrase: restorePass)
                                }
                            }
                            .font(.system(size: 12, weight: .medium))
                            .buttonStyle(BlinkTonalButtonStyle(tint: pal.primary))
                            .disabled(vm.appBackupStore.isProcessing)
                        }
                    }
                }

                if let summary = vm.appBackupStore.inspectedSummary {
                    Divider().overlay(pal.outlineVariant)
                    summaryView(summary)

                    Button {
                        Task {
                            let ok = await vm.appBackupStore.mergeInspectedBackup(passphrase: restorePass)
                            if ok {
                                clearSensitiveFields()
                                dismiss()
                            }
                        }
                    } label: {
                        Label(strings.appBackupMergeBtn, systemImage: "arrow.triangle.merge")
                            .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(BlinkTonalButtonStyle(tint: pal.primary))
                    .disabled(vm.appBackupStore.isProcessing)

                    if summary.includesIdentity {
                        Button(role: .destructive) {
                            showReplaceConfirm = true
                        } label: {
                            Label(strings.appBackupReplaceBtn, systemImage: "exclamationmark.triangle")
                                .frame(maxWidth: .infinity)
                        }
                        .buttonStyle(BlinkTonalButtonStyle(tint: pal.error))
                        .disabled(vm.appBackupStore.isProcessing)
                    }
                }
            }
        }
    }

    private func summaryView(_ s: FfiAppBackupSummary) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(strings.appBackupSummaryTitle)
                .font(.system(size: 13, weight: .semibold))
                .foregroundStyle(pal.onSurface)
            Text(
                "\(strings.appBackupStatDevices): \(s.deviceCount) · \(strings.appBackupStatChats): \(s.conversationCount) · \(strings.appBackupStatMsgs): \(s.messageCount)"
            )
            .font(.system(size: 12))
            .foregroundStyle(pal.onSurfaceVariant)
            Text(
                "TOTP: \(s.totpCount) · \(strings.toolClipboardTitle): \(s.clipboardCount) · \(formatBlinkBytes(s.archiveSizeBytes))"
            )
            .font(.system(size: 12))
            .foregroundStyle(pal.onSurfaceVariant)
            if s.includesIdentity {
                BlinkStatusPill(
                    strings.appBackupHasIdentity,
                    foreground: pal.warning,
                    background: pal.badgeBg(pal.warning),
                    systemImage: "key.fill"
                )
            }
        }
    }

    private func secureField(_ placeholder: String, text: Binding<String>) -> some View {
        SecureField(placeholder, text: text)
            .font(.system(size: 14))
            .padding(.horizontal, 12)
            .padding(.vertical, 10)
            .background(RoundedRectangle(cornerRadius: 12).fill(pal.surfaceLow))
            .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(pal.outlineVariant, lineWidth: 0.5))
    }

    private func clearSensitiveFields() {
        exportPass = ""
        exportConfirm = ""
        restorePass = ""
        localError = nil
    }

    private func closeAndCleanup() {
        clearSensitiveFields()
        vm.appBackupStore.clearInspection()
        dismiss()
    }
}
