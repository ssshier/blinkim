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
    @State private var showNewGroup = false
    @State private var showManualConnect = false
    @State private var newGroupTitle = ""
    @State private var selectedMembers: Set<Data> = []
    @State private var manualAddress = ""

    public init() {}

    private var filteredConversations: [FfiConversationSummary] {
        vm.conversations.filter { conv in
            let matchesFilter: Bool
            switch filter {
            case .all: matchesFilter = true
            case .unread: matchesFilter = conv.unreadCount > 0
            case .groups: matchesFilter = conv.convType == 1
            case .myDevices: matchesFilter = conv.convType == 2
            }
            let matchesQuery = searchText.trimmingCharacters(in: .whitespaces).isEmpty
                || conv.title.localizedCaseInsensitiveContains(searchText)
                || (conv.lastPreview?.localizedCaseInsensitiveContains(searchText) ?? false)
            return matchesFilter && matchesQuery
        }
    }

    public var body: some View {
        NavigationStack {
            BlinkBackdrop {
                ScrollView {
                VStack(spacing: 12) {
                    // Header
                    HStack(spacing: 10) {
                        BlinkSelfAvatar(size: 34)
                        Text(strings.chatTitle)
                            .font(.system(size: 20, weight: .bold))
                            .foregroundStyle(pal.onSurface)
                        Text(vm.selfFingerprint)
                            .font(.system(size: 11.5, weight: .medium, design: .monospaced))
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

                    if filteredConversations.isEmpty {
                        VStack(spacing: 10) {
                            Image(systemName: "bubble.left.and.bubble.right")
                                .font(.system(size: 28))
                                .foregroundStyle(pal.primary.opacity(0.65))
                                .frame(width: 56, height: 56)
                                .background(Circle().fill(pal.tintSoft))
                            Text(strings.emptyChats)
                                .font(.system(size: 13.5))
                                .foregroundStyle(pal.onSurfaceVariant)
                        }
                        .padding(.vertical, 48)
                    } else {
                        BlinkGlassCard(cornerRadius: 18, padding: 6) {
                            LazyVStack(spacing: 0) {
                                ForEach(Array(filteredConversations.enumerated()), id: \.element.convId) { idx, conv in
                                    NavigationLink(value: conv.convId) {
                                        conversationRow(conv)
                                    }
                                    .buttonStyle(.plain)
                                    .contextMenu {
                                        Button {
                                            vm.togglePin(conv)
                                        } label: {
                                            Label(conv.pinned ? strings.unpinAction : strings.pinAction,
                                                  systemImage: conv.pinned ? "pin.slash" : "pin")
                                        }
                                        Button(role: .destructive) {
                                            vm.deleteConversation(conv.convId)
                                        } label: {
                                            Label(strings.deleteConversation, systemImage: "trash")
                                        }
                                    }
                                    if idx < filteredConversations.count - 1 {
                                        Divider()
                                            .padding(.leading, 68)
                                            .overlay(pal.outlineVariant)
                                    }
                                }
                            }
                        }
                    }
                }
                .padding(.horizontal, 16)
                .padding(.bottom, 96)
            }
            }
            .toolbar(.hidden, for: .navigationBar)
            .navigationDestination(for: Data.self) { convId in
                ChatDetailView(convId: convId)
                    .onAppear { vm.openConversation(convId) }
                    .onDisappear { vm.activeConvId = nil }
            }
            .sheet(isPresented: $showNewGroup) {
                newGroupSheet
            }
            .alert(strings.manualConnectTitle, isPresented: $showManualConnect) {
                TextField(strings.manualConnectPlaceholder, text: $manualAddress)
                Button(strings.actionCancel, role: .cancel) {}
                Button(strings.manualConnectAction) {
                    vm.connectManualAddress(manualAddress)
                }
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
                    .font(.system(size: 12.5, weight: active ? .semibold : .medium))
                if count > 0 {
                    Text("\(count)")
                        .font(.system(size: 10.5, weight: .bold))
                        .padding(.horizontal, 5)
                        .padding(.vertical, 1)
                        .background(Capsule().fill(active ? pal.onPrimary.opacity(0.22) : pal.tintSoft))
                }
            }
            .foregroundStyle(active ? pal.onPrimary : pal.onSurfaceVariant)
            .padding(.horizontal, 13)
            .padding(.vertical, 7)
            .background(Capsule().fill(active ? pal.primary : pal.controlTrack))
        }
        .buttonStyle(.plain)
    }

    private func conversationRow(_ conv: FfiConversationSummary) -> some View {
        let isGroup = conv.convType == 1
        let isSelf = conv.convType == 2
        return HStack(spacing: 12) {
            ZStack {
                Circle()
                    .fill(isGroup ? pal.controlTrack : pal.tintSoft)
                    .frame(width: 44, height: 44)
                if isSelf {
                    Image(systemName: "bookmark.fill")
                        .font(.system(size: 17))
                        .foregroundStyle(pal.primary)
                } else if isGroup {
                    Image(systemName: "person.2.fill")
                        .font(.system(size: 17))
                        .foregroundStyle(pal.onSurfaceVariant)
                } else {
                    Text(String(conv.title.prefix(1)).uppercased())
                        .font(.system(size: 16, weight: .semibold))
                        .foregroundStyle(pal.primary)
                }
            }
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 5) {
                    Text(conv.title)
                        .font(.system(size: 14.5, weight: .semibold))
                        .foregroundStyle(pal.onSurface)
                        .lineLimit(1)
                    if isSelf {
                        Image(systemName: "checkmark.shield.fill")
                            .font(.system(size: 12))
                            .foregroundStyle(pal.success)
                    }
                    Spacer()
                    if conv.lastMsgHlc > 0 {
                        Text(formatHlcTime(conv.lastMsgHlc))
                            .font(.system(size: 11))
                            .foregroundStyle(pal.onSurfaceVariant)
                    }
                }
                HStack(spacing: 6) {
                    Text(conv.lastPreview ?? "E2EE")
                        .font(.system(size: 12.5))
                        .foregroundStyle(pal.onSurfaceVariant)
                        .lineLimit(1)
                    Spacer()
                    if conv.pinned {
                        Image(systemName: "pin.fill")
                            .font(.system(size: 10))
                            .foregroundStyle(pal.onSurfaceVariant.opacity(0.7))
                    }
                    if conv.unreadCount > 0 {
                        Text("\(conv.unreadCount)")
                            .font(.system(size: 10.5, weight: .bold))
                            .foregroundStyle(pal.onPrimary)
                            .padding(.horizontal, 6)
                            .padding(.vertical, 2)
                            .background(Capsule().fill(pal.primary))
                    }
                }
            }
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 10)
        .contentShape(Rectangle())
    }

    private var newGroupSheet: some View {
        NavigationStack {
            List {
                Section {
                    TextField(strings.groupNamePlaceholder, text: $newGroupTitle)
                }
                Section(strings.discoveredHeader) {
                    ForEach(vm.devices.filter { $0.deviceId != vm.selfDeviceId }, id: \.deviceId) { dev in
                        let checked = selectedMembers.contains(dev.deviceId)
                        Button {
                            if checked { selectedMembers.remove(dev.deviceId) }
                            else { selectedMembers.insert(dev.deviceId) }
                        } label: {
                            HStack {
                                Text(dev.nickname).foregroundStyle(pal.onSurface)
                                Spacer()
                                if checked {
                                    Image(systemName: "checkmark.circle.fill").foregroundStyle(pal.primary)
                                }
                            }
                        }
                    }
                }
            }
            .navigationTitle(strings.newGroupTitle)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(strings.actionCancel) { showNewGroup = false }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(strings.actionConfirm) {
                        vm.createGroup(title: newGroupTitle, memberIds: Array(selectedMembers))
                        showNewGroup = false
                    }
                    .disabled(newGroupTitle.trimmingCharacters(in: .whitespaces).isEmpty)
                }
            }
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
