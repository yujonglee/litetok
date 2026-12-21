"use client"

import {
  flexRender,
  getCoreRowModel,
  getFilteredRowModel,
  getPaginationRowModel,
  getSortedRowModel,
  useReactTable,
  type ColumnDef,
  type PaginationState,
  type Row,
  type SortingFn,
  type SortingState,
  type VisibilityState,
} from "@tanstack/react-table"
import { focusRing } from "../lib/styles"
import { cn } from "../lib/utils"
import {
  ArrowDown,
  ArrowUp,
  ArrowUpDown,
  ChevronLeft,
  ChevronRight,
  Search,
  SlidersHorizontal,
} from "lucide-react"
import * as React from "react"
import { Button } from "./button"
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from "./dropdown-menu"
import { Input } from "./input"
import {
  Table,
  TableBody,
  TableCaption,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "./table"

export type DataTableProps<TData, TValue = unknown> = Omit<
  React.ComponentProps<"div">,
  "children"
> & {
  columns: ColumnDef<TData, TValue>[]
  data: TData[]
  caption?: string
  filterable?: boolean
  filterPlaceholder?: string
  filterLabel?: string
  sortable?: boolean
  columnVisibility?: boolean
  pageSize?: number
  emptyMessage?: string
  firstColumnAsRowHeader?: boolean
  tableClassName?: string
  headerCellClassName?: string
  cellClassName?: string
}

function DataTable<TData, TValue = unknown>({
  columns,
  data,
  caption,
  filterable = false,
  filterPlaceholder = "Filter rows...",
  filterLabel = "Filter rows",
  sortable = false,
  columnVisibility: enableColumnVisibility = false,
  pageSize,
  emptyMessage = "No matching rows.",
  firstColumnAsRowHeader = false,
  className,
  tableClassName,
  headerCellClassName,
  cellClassName,
  ...props
}: DataTableProps<TData, TValue>) {
  const [sorting, setSorting] = React.useState<SortingState>([])
  const [globalFilter, setGlobalFilter] = React.useState("")
  const [columnVisibility, setColumnVisibility] =
    React.useState<VisibilityState>({})
  const [pagination, setPagination] = React.useState<PaginationState>({
    pageIndex: 0,
    pageSize: pageSize ?? Math.max(data.length, 1),
  })

  const effectivePageSize = pageSize ?? Math.max(data.length, 1)
  const maxPageIndex = Math.max(
    0,
    Math.ceil(data.length / effectivePageSize) - 1
  )
  const effectivePagination = React.useMemo<PaginationState>(
    () => ({
      pageIndex: pageSize ? Math.min(pagination.pageIndex, maxPageIndex) : 0,
      pageSize: effectivePageSize,
    }),
    [effectivePageSize, maxPageIndex, pageSize, pagination.pageIndex]
  )

  const table = useReactTable({
    data,
    columns,
    sortDescFirst: false,
    state: {
      sorting: sortable ? sorting : [],
      globalFilter: filterable ? globalFilter : "",
      columnVisibility: enableColumnVisibility ? columnVisibility : {},
      pagination: effectivePagination,
    },
    enableSorting: sortable,
    enableGlobalFilter: filterable,
    enableHiding: enableColumnVisibility,
    onSortingChange: (updater) => {
      setSorting(updater)
      setPagination((current) => ({ ...current, pageIndex: 0 }))
    },
    onGlobalFilterChange: (updater) => {
      setGlobalFilter(updater)
      setPagination((current) => ({ ...current, pageIndex: 0 }))
    },
    onColumnVisibilityChange: setColumnVisibility,
    onPaginationChange: setPagination,
    getCoreRowModel: getCoreRowModel(),
    getFilteredRowModel: filterable ? getFilteredRowModel() : undefined,
    getSortedRowModel: sortable ? getSortedRowModel() : undefined,
    getPaginationRowModel: pageSize ? getPaginationRowModel() : undefined,
  })

  const filteredRowCount = table.getFilteredRowModel().rows.length
  const totalRowCount = data.length
  const pageCount = pageSize ? Math.max(1, table.getPageCount()) : 1
  const currentPageIndex = Math.min(
    effectivePagination.pageIndex,
    pageCount - 1
  )
  const rows = table.getRowModel().rows
  const visibleColumnCount = Math.max(1, table.getVisibleLeafColumns().length)
  const hideableColumns = enableColumnVisibility
    ? table.getAllColumns().filter((col) => col.getCanHide())
    : []
  const showToolbar = filterable || hideableColumns.length > 0

  return (
    <div
      data-slot="data-table"
      className={cn("flex flex-col gap-2", className)}
      {...props}
    >
      {showToolbar && (
        <div
          data-slot="data-table-toolbar"
          className="flex flex-wrap items-center justify-between gap-2"
        >
          {filterable && (
            <div
              data-slot="data-table-filter"
              className="relative w-full max-w-xs"
            >
              <Search
                aria-hidden="true"
                className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-muted-foreground"
              />
              <Input
                type="search"
                value={globalFilter}
                onChange={(event) => {
                  table.setGlobalFilter(event.target.value)
                }}
                placeholder={filterPlaceholder}
                aria-label={filterLabel}
                className="h-7 pl-8 font-mono text-xs"
              />
            </div>
          )}

          <div className="ml-auto flex items-center gap-2">
            {filterable && (
              <span
                data-slot="data-table-count"
                aria-live="polite"
                aria-atomic="true"
                className="font-mono text-[11px] text-muted-foreground"
              >
                {filteredRowCount === totalRowCount
                  ? `${totalRowCount} rows`
                  : `${filteredRowCount} of ${totalRowCount} rows`}
              </span>
            )}
            {hideableColumns.length > 0 && (
              <DropdownMenu>
                <DropdownMenuTrigger
                  data-slot="data-table-column-toggle"
                  render={
                    <Button
                      size="xs"
                      variant="outline"
                      className="font-mono text-[11px]"
                    >
                      <SlidersHorizontal
                        aria-hidden="true"
                        className="size-3"
                      />
                      Columns
                    </Button>
                  }
                />
                <DropdownMenuContent align="end" className="min-w-36">
                  {hideableColumns.map((col) => (
                    <DropdownMenuCheckboxItem
                      key={col.id}
                      className="font-mono text-xs"
                      checked={col.getIsVisible()}
                      onCheckedChange={(checked) =>
                        col.toggleVisibility(Boolean(checked))
                      }
                    >
                      {typeof col.columnDef.header === "string"
                        ? col.columnDef.header
                        : col.id}
                    </DropdownMenuCheckboxItem>
                  ))}
                </DropdownMenuContent>
              </DropdownMenu>
            )}
          </div>
        </div>
      )}

      <Table className={tableClassName}>
        {caption && <TableCaption className="sr-only">{caption}</TableCaption>}
        <TableHeader>
          {table.getHeaderGroups().map((headerGroup) => (
            <TableRow key={headerGroup.id}>
              {headerGroup.headers.map((header) => {
                const canSort = sortable && header.column.getCanSort()
                const sorted = canSort ? header.column.getIsSorted() : false
                const alignRight =
                  (
                    header.column.columnDef.meta as
                      | { align?: "left" | "right" }
                      | undefined
                  )?.align === "right"
                return (
                  <TableHead
                    key={header.id}
                    scope="col"
                    aria-sort={
                      !canSort
                        ? undefined
                        : sorted === "asc"
                          ? "ascending"
                          : sorted === "desc"
                            ? "descending"
                            : "none"
                    }
                    className={headerCellClassName}
                  >
                    {header.isPlaceholder ? null : canSort ? (
                      <button
                        type="button"
                        data-slot="data-table-sort-trigger"
                        data-state={sorted || "none"}
                        onClick={header.column.getToggleSortingHandler()}
                        className={cn(
                          "inline-flex cursor-pointer items-center gap-1 rounded-sm transition-colors hover:text-foreground",
                          focusRing,
                          alignRight && "flex-row-reverse",
                          sorted && "text-foreground"
                        )}
                      >
                        <span>
                          {flexRender(
                            header.column.columnDef.header,
                            header.getContext()
                          )}
                        </span>
                        {sorted === "asc" ? (
                          <ArrowUp aria-hidden="true" className="size-3" />
                        ) : sorted === "desc" ? (
                          <ArrowDown aria-hidden="true" className="size-3" />
                        ) : (
                          <ArrowUpDown
                            aria-hidden="true"
                            className="size-3 opacity-40"
                          />
                        )}
                      </button>
                    ) : (
                      flexRender(
                        header.column.columnDef.header,
                        header.getContext()
                      )
                    )}
                  </TableHead>
                )
              })}
            </TableRow>
          ))}
        </TableHeader>
        <TableBody>
          {rows.length === 0 ? (
            <TableRow>
              <TableCell
                data-slot="data-table-empty"
                colSpan={visibleColumnCount}
                className="py-4 text-center text-xs text-muted-foreground"
              >
                {emptyMessage}
              </TableCell>
            </TableRow>
          ) : (
            rows.map((row) => (
              <TableRow key={row.id}>
                {row.getVisibleCells().map((cell, cellIndex) =>
                  firstColumnAsRowHeader && cellIndex === 0 ? (
                    <TableHead
                      key={cell.id}
                      scope="row"
                      className={cellClassName}
                    >
                      {flexRender(
                        cell.column.columnDef.cell,
                        cell.getContext()
                      )}
                    </TableHead>
                  ) : (
                    <TableCell key={cell.id} className={cellClassName}>
                      {flexRender(
                        cell.column.columnDef.cell,
                        cell.getContext()
                      )}
                    </TableCell>
                  )
                )}
              </TableRow>
            ))
          )}
        </TableBody>
      </Table>

      {pageSize && pageCount > 1 && (
        <nav
          data-slot="data-table-pagination"
          aria-label="Table pagination"
          className="flex items-center justify-between gap-2 border-t border-border pt-2 font-mono text-[11px] text-muted-foreground"
        >
          <span aria-live="polite" aria-atomic="true">
            {currentPageIndex * pageSize + 1}–
            {Math.min((currentPageIndex + 1) * pageSize, filteredRowCount)} of{" "}
            {filteredRowCount}
          </span>
          <div className="flex items-center gap-1">
            <Button
              size="xs"
              variant="ghost"
              aria-label="Previous page"
              disabled={!table.getCanPreviousPage()}
              onClick={() => table.previousPage()}
            >
              <ChevronLeft aria-hidden="true" className="size-3.5" />
              Prev
            </Button>
            <Button
              size="xs"
              variant="ghost"
              aria-label="Next page"
              disabled={!table.getCanNextPage()}
              onClick={() => table.nextPage()}
            >
              Next
              <ChevronRight aria-hidden="true" className="size-3.5" />
            </Button>
          </div>
        </nav>
      )}
    </div>
  )
}

export { DataTable }
export type { ColumnDef, Row, SortingFn }
