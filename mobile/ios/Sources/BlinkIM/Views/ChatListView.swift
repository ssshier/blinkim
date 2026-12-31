import SwiftUI

private enum ChatFilter: String, CaseIterable, Identifiable {
    case all, unread, groups, myDevices
    var id: String { rawValue }
}

public struct ChatListView: View {
    @EnvironmentObject private var vm: BlinkViewModel
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings

    @State private var searchText = ""
    @State private var filter: ChatFilter = .all
    @State private var navPath: [Data] = []
    @State private var showNewGroup = false
    @State private var showManualConnect = false
    @State private var newGroupTitle = ""
    @State private var selectedMembers: Set<Data> = []
    @State private var manualAddress = ""
    @State private var convToDelete: FfiConversationSummary?

    public init() {}

    private func displayTitle(for conv: FfiConversationSummary) -> String {
        if conv.convType == .selfCluster && (conv.title.isEmpty || conv.title == "我的设备") {
            return strings.filterMyDevices
        }
        return conv.title
    }

    private var filteredConversations: [FfiConversationSummary] {
        vm.conversations.filter { conv in
            let matchesFilter: Bool
            switch filter {
            case .all: matchesFilter = true
            case .unread: matchesFilter = conv.unreadCount > 0
            case .groups: matchesFilter = conv.convType == .group
            case .myDevices: matchesFilter = conv.convType == .selfCluster
            }
            let title = displayTitle(for: conv)
            let matchesQuery = searchText.trimmingCharacters(in: .whitespaces).isEmpty
                || title.localizedCaseInsensitiveContains(searchText)
                || conv.title.localizedCaseInsensitiveContains(searchText)
                || (conv.lastPreview?.localizedCaseInsensitiveContains(searchText) ?? false)
            return matchesFilter && matchesQuery
        }
    }

    public var body: some View {
        NavigationStack(path: $navPath) {
            BlinkBackdrop {
                List {
                    VStack(spacing: 12) {
                        // Header
                        HStack(spacing: 10) {
                            BlinkSelfAvatar(size: 34)
                            Text(strings.chatTitle)
                                .font(.system(size: BlinkType.title, weight: .bold))
                                .foregroundStyle(pal.onSurface)
                            Text(vm.selfFingerprint)
                                .font(.system(size: BlinkType.caption, weight: .medium, design: .monospaced))
                                .foregroundStyle(pal.onSurfaceVariant)
                                .padding(.horizontal, 8)
                                .padding(.vertical, 3)
                                .background(Capsule().fill(pal.controlTrack))
                            Spacer()
                            Menu {
                                Button {
                                    selectedMembers = []
                                    newGroupTitle = ""
                                    showNewGroup = true
                                } label: {
                                    Label(strings.newGroupTitle, systemImage: "person.2.badge.plus")
                                }
                                Button {
                                    manualAddress = ""
                                    showManualConnect = true
                                } label: {
                                    Label(strings.manualConnectTitle, systemImage: "link")
                                }
                            } label: {
                                BlinkCircleIconButton(systemImage: "square.and.pencil", tint: pal.primary) {}
                                    .allowsHitTesting(false)
                            }
                            .accessibilityLabel(strings.actionMoreActions)
                        }
                        .padding(.top, 4)

                        BlinkSearchField(strings.chatSearchPlaceholder, text: $searchText)

                        // Filter chips
                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack(spacing: 8) {
                                filterChip(.all, label: strings.filterAll, count: 0)
                                filterChip(.unread, label: strings.filterUnread,
                                           count: vm.conversations.filter { $0.unreadCount > 0 }.count)
                                filterChip(.groups, label: strings.filterGroups, count: 0)
                                filterChip(.myDevices, label: strings.filterMyDevices, count: 0)
                            }
                        }
                    }
                    .padding(.horizontal, 16)
                    .padding(.bottom, 12)
                    .listRowBackground(Color.clear)
                    .listRowSeparator(.hidden)
                    .listRowInsets(EdgeInsets())

                    if filteredConversations.isEmpty {
                        VStack(spacing: 10) {
                            Image(systemName: "bubble.left.and.bubble.right")
                                .font(.system(size: 32))
                                .foregroundStyle(pal.primary.opacity(0.65))
                                .frame(width: 64, height: 64)
                                .background(Circle().fill(pal.tintSoft))
                            Text(strings.emptyChats)
                                .font(.system(size: BlinkType.ui))
                                .foregroundStyle(pal.onSurfaceVariant)
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 48)
                        .listRowBackground(Color.clear)
                        .listRowSeparator(.hidden)
                        .listRowInsets(EdgeInsets())
                    } else {
                        ForEach(filteredConversations, id: \.convId) { conv in
                            VStack(spacing: 0) {
                                Button {
                                    if navPath.last != conv.convId {
                                        vm.openConversation(conv.convId)
                                        navPath = [conv.convId]
                                    }
                                } label: {
                                    conversationRow(conv)
                                }
                                .buttonStyle(.plain)
                                Rectangle()
                                    .fill(pal.outlineVariant)
                                    .frame(height: 0.5)
                                    .padding(.leading, 56)
                            }
                            .padding(.horizontal, 16)
                            .listRowBackground(Color.clear)
                            .listRowSeparator(.hidden)
                            .listRowInsets(EdgeInsets())
                            .swipeActions(edge: .leading, allowsFullSwipe: true) {
                                if conv.unreadCount > 0 {
                                    Button {
                                        vm.markConversationRead(conv)
                                    } label: {
                                        Label(strings.markReadAction, systemImage: "checkmark.message.fill")
                                    }
                                    .tint(pal.primary)
                                }
                            }
                            .swipeActions(edge: .trailing, allowsFullSwipe: true) {
                                if conv.convType != .selfCluster {
                                    Button {
                                        convToDelete = conv
                                    } label: {
                                        Label(strings.actionDelete, systemImage: "trash.fill")
                                    }
                                    .tint(pal.error)
                                }
                            }
                            .contextMenu {
                                Button {
                                    vm.togglePin(conv)
                                } label: {
                                    Label(conv.pinned ? strings.unpinAction : strings.pinAction,
                                          systemImage: conv.pinned ? "pin.slash" : "pin")
                                }
                                if conv.unreadCount > 0 {
                                    Button {
                                        vm.markConversationRead(conv)
                                    } label: {
                                        Label(strings.markReadAction, systemImage: "checkmark.message")
                                    }
                                }
                                if conv.convType != .selfCluster {
                                    Button(role: .destructive) {
                                        convToDelete = conv
                                    } label: {
                                        Label(strings.deleteConversation, systemImage: "trash")
                                    }
                                }
                            }
                        }
                    }

                    Color.clear
                        .frame(height: 96)
                        .listRowBackground(Color.clear)
                        .listRowSeparator(.hidden)
                        .listRowInsets(EdgeInsets())
                }
                .listStyle(.plain)
                .scrollContentBackground(.hidden)
                .environment(\.defaultMinListRowHeight, 0)
                .scrollDismissesKeyboard(.interactively)
            }
            .toolbar(.hidden, for: .navigationBar)
            .navigationDestination(for: Data.self) { convId in
                ChatDetailView(convId: convId)
            }
            .sheet(item: $convToDelete) { conv in
                BlinkSheetScaffold(title: strings.deleteConversation, subtitle: displayTitle(for: conv)) {
                    Text(strings.deleteConversationInfo)
                        .font(.system(size: BlinkType.meta))
                        .foregroundStyle(pal.onSurfaceVariant)
                        .fixedSize(horizontal: false, vertical: true)
                } footer: {
                    Button(strings.actionCancel) { convToDelete = nil }
                        .buttonStyle(BlinkTonalButtonStyle(fullWidth: true))
                    Button(strings.actionDelete) {
                        vm.deleteConversation(conv.convId)
                        convToDelete = nil
                    }
                    .buttonStyle(BlinkDestructiveButtonStyle(fullWidth: true))
                }
                .presentationDetents([.height(250)])
            }
            .onChange(of: vm.pendingOpenConvId) { _, pending in
                guard let id = pending else { return }
                vm.pendingOpenConvId = nil
                if navPath.last != id {
                    vm.openConversation(id)
                    navPath = [id]
                }
            }
            .onChange(of: navPath) { _, newPath in
                if newPath.isEmpty && vm.activeConvId != nil {
                    vm.closeActiveConversation()
                }
            }
            .sheet(isPresented: $showNewGroup) {
                newGroupSheet
                    .presentationDetents([.medium, .large])
            }
            .sheet(isPresented: $showManualConnect) {
                manualConnectSheet
                    .presentationDetents([.height(250)])
            }
            .onAppear {
                if let pending = vm.pendingOpenConvId {
                    vm.pendingOpenConvId = nil
                    if navPath.last != pending {
                        vm.openConversation(pending)
                        navPath = [pending]
                    }
                }
                #if DEBUG
                let sheet = ProcessInfo.processInfo.environment["BLINK_SHEET"]
                if sheet == "newgroup" { showNewGroup = true }
                if sheet == "manual" { showManualConnect = true }
                if ProcessInfo.processInfo.environment["BLINK_OPEN_FIRST_CHAT"] == "1",
                   let first = vm.conversations.first?.convId {
                    vm.pendingOpenConvId = first
                }
                #endif
            }
        }
    }

    private func filterChip(_ f: ChatFilter, label: String, count: Int) -> some View {
        let active = filter == f
        return Button {
            filter = f
        } label: {
            HStack(spacing: 5) {
                Text(label)
                    .font(.system(size: BlinkType.meta, weight: active ? .semibold : .medium))
                if count > 0 {
                    BlinkCountBadge(
                        count: count,
                        containerColor: active ? pal.onPrimary.opacity(0.22) : pal.tintSoft,
                        contentColor: active ? pal.onPrimary : pal.primary,
                        size: 17,
                        fontSize: 10
                    )
                }
            }
            .foregroundStyle(active ? pal.onPrimary : pal.onSurfaceVariant)
            .padding(.horizontal, 13)
            .padding(.vertical, 7)
            .blinkLiquidGlass(
                in: Capsule(),
                tint: active ? pal.primary : nil,
                interactive: true
            ) {
                Capsule().fill(active ? pal.primary : pal.controlTrack)
            }
        }
        .buttonStyle(.plain)
    }

    private func conversationRow(_ conv: FfiConversationSummary) -> some View {
        let isGroup = conv.convType == .group
        let isSelf = conv.convType == .selfCluster
        return HStack(spacing: 12) {
            ZStack {
                Circle()
                    .fill(isGroup ? pal.controlTrack : pal.tintSoft)
                    .frame(width: 46, height: 46)
                if isSelf {
                    Image(systemName: "bookmark.fill")
                        .font(.system(size: BlinkIcon.card))
                        .foregroundStyle(pal.primary)
                } else if isGroup {
                    Image(systemName: "person.2.fill")
                        .font(.system(size: BlinkIcon.card))
                        .foregroundStyle(pal.onSurfaceVariant)
                } else {
                    Text(String(conv.title.prefix(1)).uppercased())
                        .font(.system(size: 18, weight: .semibold))
                        .foregroundStyle(pal.primary)
                }
            }
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 5) {
                    Text(displayTitle(for: conv))
                        .font(.system(size: BlinkType.body, weight: conv.unreadCount > 0 ? .semibold : .medium))
                        .foregroundStyle(pal.onSurface)
                        .lineLimit(1)
                    if isSelf {
                        Image(systemName: "checkmark.shield.fill")
                            .font(.system(size: BlinkIcon.inline))
                            .foregroundStyle(pal.success)
                    }
                    Spacer()
                    if conv.lastMsgHlc > 0 {
                        Text(formatHlcTime(conv.lastMsgHlc))
                            .font(.system(size: BlinkType.caption))
                            .foregroundStyle(pal.onSurfaceVariant)
                    }
                }
                HStack(spacing: 6) {
                    Text(conv.lastPreview ?? "E2EE")
                        .font(.system(size: BlinkType.meta))
                        .foregroundStyle(pal.onSurfaceVariant)
                        .lineLimit(1)
                    Spacer()
                    if conv.pinned {
                        Image(systemName: "pin.fill")
                            .font(.system(size: BlinkIcon.micro))
                            .foregroundStyle(pal.onSurfaceVariant.opacity(0.7))
                    }
                    if conv.unreadCount > 0 {
                        BlinkCountBadge(
                            count: Int(conv.unreadCount),
                            containerColor: pal.primary,
                            contentColor: pal.onPrimary,
                            size: 20,
                            fontSize: 11
                        )
                    }
                }
            }
        }
        .padding(.horizontal, 0)
        .padding(.vertical, 12)
        .contentShape(Rectangle())
    }

    private var newGroupSheet: some View {
        BlinkSheetScaffold(title: strings.newGroupTitle) {
            BlinkGlassCard(cornerRadius: 16, padding: 14) {
                VStack(alignment: .leading, spacing: 8) {
                    Text(strings.groupNamePlaceholder)
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundStyle(pal.primary)
                    BlinkTextField(strings.groupNamePlaceholder, text: $newGroupTitle, systemImage: "person.2")
                }
            }

            let candidates = vm.devices.filter { $0.deviceId != vm.selfDeviceId }
            if !candidates.isEmpty {
                Text(strings.discoveredHeader)
                    .font(.system(size: 12.5, weight: .semibold))
                    .foregroundStyle(pal.onSurfaceVariant)
                    .padding(.horizontal, 4)

                BlinkGlassCard(cornerRadius: 16, padding: 6) {
                    VStack(spacing: 0) {
                        ForEach(Array(candidates.enumerated()), id: \.element.deviceId) { idx, dev in
                            let checked = selectedMembers.contains(dev.deviceId)
                            Button {
                                if checked { selectedMembers.remove(dev.deviceId) }
                                else { selectedMembers.insert(dev.deviceId) }
                            } label: {
                                HStack(spacing: 12) {
                                    Image(systemName: (dev.osName.lowercased().contains("android") || dev.osName.lowercased().contains("ios")) ? "iphone" : "laptopcomputer")
                                        .font(.system(size: 18))
                                        .foregroundStyle(pal.primary)
                                        .frame(width: 38, height: 38)
                                        .background(Circle().fill(pal.tintSoft))
                                    VStack(alignment: .leading, spacing: 1) {
                                        Text(dev.nickname)
                                            .font(.system(size: 14, weight: .medium))
                                            .foregroundStyle(pal.onSurface)
                                        Text(dev.shortFingerprint)
                                            .font(.system(size: 11, design: .monospaced))
                                            .foregroundStyle(pal.onSurfaceVariant)
                                    }
                                    Spacer()
                                    BlinkCheckCircle(checked: checked)
                                }
                                .padding(.horizontal, 10)
                                .padding(.vertical, 9)
                                .contentShape(Rectangle())
                            }
                            .buttonStyle(.plain)
                            if idx < candidates.count - 1 {
                                Divider().padding(.leading, 56).overlay(pal.outlineVariant)
                            }
                        }
                    }
                }
            }
        } footer: {
            Button(strings.actionCancel) { showNewGroup = false }
                .buttonStyle(BlinkTonalButtonStyle(fullWidth: true))
            Button(strings.actionConfirm) {
                vm.createGroup(title: newGroupTitle, memberIds: Array(selectedMembers))
                showNewGroup = false
            }
            .buttonStyle(BlinkPrimaryButtonStyle(fullWidth: true))
            .disabled(newGroupTitle.trimmingCharacters(in: .whitespaces).isEmpty)
        }
    }

    private var manualConnectSheet: some View {
        BlinkSheetScaffold(title: strings.manualConnectTitle) {
            BlinkGlassCard(cornerRadius: 16, padding: 14) {
                BlinkTextField(
                    strings.manualConnectPlaceholder,
                    text: $manualAddress,
                    systemImage: "globe",
                    monospaced: true
                )
            }
        } footer: {
            Button(strings.actionCancel) { showManualConnect = false }
                .buttonStyle(BlinkTonalButtonStyle(fullWidth: true))
            Button(strings.manualConnectAction) {
                vm.connectManualAddress(manualAddress)
                showManualConnect = false
            }
            .buttonStyle(BlinkPrimaryButtonStyle(fullWidth: true))
            .disabled(manualAddress.trimmingCharacters(in: .whitespaces).isEmpty)
        }
    }

    private func formatHlcTime(_ hlc: UInt64) -> String {
        let ms = hlc >> 16
        guard ms > 0 else { return "" }
        let date = Date(timeIntervalSince1970: TimeInterval(ms) / 1000.0)
        let f = DateFormatter()
        f.dateFormat = Calendar.current.isDateInToday(date) ? "HH:mm" : "MM/dd"
        return f.string(from: date)
    }
}
