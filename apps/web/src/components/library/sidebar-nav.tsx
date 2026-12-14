"use client"

import {
	FolderIcon,
	FoldersIcon,
	ImportIcon,
	InboxIcon,
	LayoutGridIcon,
	LogOutIcon,
	PlugIcon,
	PlusIcon,
	PuzzleIcon,
	Settings2Icon,
	SparklesIcon,
	UserIcon,
} from "lucide-react"
import Link from "next/link"
import { usePathname, useRouter, useSearchParams } from "next/navigation"

import { Badge } from "@/components/ui/badge"
import {
	DropdownMenu,
	DropdownMenuContent,
	DropdownMenuGroup,
	DropdownMenuItem,
	DropdownMenuLabel,
	DropdownMenuSeparator,
	DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import {
	Sidebar,
	SidebarContent,
	SidebarFooter,
	SidebarGroup,
	SidebarGroupAction,
	SidebarGroupContent,
	SidebarGroupLabel,
	SidebarHeader,
	SidebarMenu,
	SidebarMenuBadge,
	SidebarMenuButton,
	SidebarMenuItem,
	SidebarMenuSub,
	SidebarMenuSubButton,
	SidebarMenuSubItem,
} from "@/components/ui/sidebar"
import { authClient } from "@/lib/auth-client"
import type { FolderSummary } from "@/lib/services/folders"
import type { TagSummary } from "@/lib/services/tags"

import { AddLinkButton } from "./add-link-dialog"
import { CommandPalette } from "./command-palette"
import { FolderDialog } from "./folder-dialog"
import { ThemeSubmenu } from "./theme-menu"

const visible_tag_count = 12

export function SidebarNav({
	folders,
	tags,
	inboxCount,
	itemCount,
	user,
}: {
	folders: FolderSummary[]
	tags: TagSummary[]
	inboxCount: number
	itemCount: number
	user: { name: string; email: string }
}) {
	const pathname = usePathname()
	const search_params = useSearchParams()
	const router = useRouter()
	const active_tags = search_params.getAll("tag")
	const current_folder_id = pathname.startsWith("/folders/") ? pathname.split("/")[2] : null

	return (
		<Sidebar variant="floating">
			<SidebarHeader className="gap-3">
				<AddLinkButton folders={folders} defaultFolderId={current_folder_id} />
				<CommandPalette folders={folders} tags={tags} />
			</SidebarHeader>
			<SidebarContent>
				<SidebarGroup>
					<SidebarMenu>
						<NavLink
							href="/"
							label="All items"
							active={pathname === "/" && active_tags.length === 0}
							count={itemCount}
							icon={<LayoutGridIcon />}
						/>
						<NavLink
							href="/inbox"
							label="Inbox"
							active={pathname === "/inbox"}
							count={inboxCount}
							icon={<InboxIcon />}
						/>
						<NavLink
							href="/folders"
							label="Folders"
							active={pathname === "/folders"}
							count={folders.length}
							icon={<FoldersIcon />}
						/>
					</SidebarMenu>
				</SidebarGroup>

				<SidebarGroup>
					<SidebarGroupLabel className="text-muted-foreground">Folders</SidebarGroupLabel>
					<FolderDialog
						trigger={
							<SidebarGroupAction aria-label="New folder">
								<PlusIcon />
							</SidebarGroupAction>
						}
					/>
					<SidebarGroupContent>
						<SidebarMenu>
							{folders
								.filter((folder) => folder.parentId === null)
								.map((folder) => {
									const children = folders.filter((child) => child.parentId === folder.id)
									return (
										<NavLink
											key={folder.id}
											href={`/folders/${folder.id}`}
											label={folder.name}
											active={current_folder_id === folder.id}
											count={folder.totalItemCount}
											icon={<FolderIcon />}
										>
											{children.length > 0 && (
												<SidebarMenuSub>
													{children.map((child) => (
														<SidebarMenuSubItem key={child.id}>
															<SidebarMenuSubButton
																className="pr-8"
																isActive={current_folder_id === child.id}
																render={
																	<Link
																		href={`/folders/${child.id}`}
																		aria-current={
																			current_folder_id === child.id ? "page" : undefined
																		}
																	/>
																}
															>
																<span className="truncate">{child.name}</span>
															</SidebarMenuSubButton>
															<span className="pointer-events-none absolute top-1 right-1 font-mono text-xs text-muted-foreground tabular-nums">
																{child.itemCount}
															</span>
														</SidebarMenuSubItem>
													))}
												</SidebarMenuSub>
											)}
										</NavLink>
									)
								})}
							{folders.length === 0 && (
								<li className="px-2 py-1 text-sm text-muted-foreground">No folders yet</li>
							)}
						</SidebarMenu>
					</SidebarGroupContent>
				</SidebarGroup>

				{tags.length > 0 && (
					<SidebarGroup>
						<SidebarGroupLabel className="text-muted-foreground">Tags</SidebarGroupLabel>
						<SidebarGroupAction render={<Link href="/tags" />} aria-label="Manage tags">
							<Settings2Icon />
						</SidebarGroupAction>
						<SidebarGroupContent>
							<ul className="flex flex-wrap gap-1.5 px-2">
								{tags.slice(0, visible_tag_count).map((tag) => {
									const active = pathname === "/" && active_tags.includes(tag.id)
									return (
										<li key={tag.id}>
											<Badge
												variant={active ? "default" : "outline"}
												className="h-6 px-2.5"
												render={
													<Link
														href={`/?tag=${tag.id}`}
														aria-current={active ? "page" : undefined}
														aria-label={`${tag.name}, ${tag.itemCount} items`}
													/>
												}
											>
												{tag.name}
											</Badge>
										</li>
									)
								})}
							</ul>
							{tags.length > visible_tag_count && (
								<p className="px-2 pt-2 text-xs text-muted-foreground">
									{tags.length - visible_tag_count} more tags
								</p>
							)}
						</SidebarGroupContent>
					</SidebarGroup>
				)}
			</SidebarContent>
			<SidebarFooter>
				<SidebarMenu>
					<SidebarMenuItem>
						<DropdownMenu>
							<DropdownMenuTrigger render={<SidebarMenuButton size="lg" />}>
								<span className="flex size-8 items-center justify-center rounded-md bg-muted text-sm font-medium">
									{user.name.slice(0, 1).toUpperCase()}
								</span>
								<span className="flex min-w-0 flex-col text-left">
									<span className="truncate text-sm font-medium">{user.name}</span>
									<span className="truncate text-xs text-muted-foreground">{user.email}</span>
								</span>
							</DropdownMenuTrigger>
							<DropdownMenuContent side="top" align="start" className="w-56">
								{/* Base UI requires a menu label to sit inside a group. */}
								<DropdownMenuGroup>
									<DropdownMenuLabel>Settings</DropdownMenuLabel>
									<DropdownMenuItem render={<Link href="/settings/extension" />}>
										<PuzzleIcon />
										Browser extension
									</DropdownMenuItem>
									<DropdownMenuItem render={<Link href="/settings/descriptions" />}>
										<SparklesIcon />
										Descriptions
									</DropdownMenuItem>
									<DropdownMenuItem render={<Link href="/settings/mcp" />}>
										<PlugIcon />
										MCP
									</DropdownMenuItem>
									<DropdownMenuItem render={<Link href="/settings/import" />}>
										<ImportIcon />
										Import
									</DropdownMenuItem>
									<DropdownMenuItem render={<Link href="/settings/account" />}>
										<UserIcon />
										Account
									</DropdownMenuItem>
								</DropdownMenuGroup>
								<DropdownMenuSeparator />
								<ThemeSubmenu />
								<DropdownMenuSeparator />
								<DropdownMenuItem
									onClick={async () => {
										await authClient.signOut()
										router.push("/sign-in")
									}}
								>
									<LogOutIcon />
									Sign out
								</DropdownMenuItem>
							</DropdownMenuContent>
						</DropdownMenu>
					</SidebarMenuItem>
				</SidebarMenu>
			</SidebarFooter>
		</Sidebar>
	)
}

function NavLink({
	href,
	label,
	active,
	count,
	icon,
	children,
}: {
	href: string
	label: string
	active: boolean
	count: number
	icon: React.ReactNode
	/** Subfolders, shown one level in. */
	children?: React.ReactNode
}) {
	return (
		<SidebarMenuItem>
			{/* Labels and counts are muted; the rows themselves keep the foreground color. */}
			<SidebarMenuButton
				isActive={active}
				className="text-sm [&_svg]:text-muted-foreground data-active:[&_svg]:text-foreground"
				render={<Link href={href} aria-current={active ? "page" : undefined} />}
			>
				{icon}
				<span className="truncate">{label}</span>
			</SidebarMenuButton>
			<SidebarMenuBadge className="font-mono text-muted-foreground tabular-nums">
				{count}
			</SidebarMenuBadge>
			{children}
		</SidebarMenuItem>
	)
}
