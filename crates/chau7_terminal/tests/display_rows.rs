use chau7_terminal::{
    CELL_FLAG_BOLD, Chau7Terminal, chau7_terminal_free_display_rows, get_cell_buffer_pool,
};

// Keep the process-wide pool isolated from the parallel library tests.
#[test]
fn fold_reuses_the_snapshot_and_packs_overlapping_utf8() {
    let terminal = Chau7Terminal::new_headless(8, 4).unwrap();
    // Dropping one trailing space puts the destination inside the next
    // three-byte cluster. Preserve its style, continuation and the blank row.
    terminal.inject_output("1234567\r\n\x1b[1m界e\u{301}\x1b[0m\r\n\r\nz\x1b[?25l".as_bytes());

    let pool = get_cell_buffer_pool();
    let spare = pool.acquire(32);
    let address = spare.as_ptr().addr();
    pool.release(spare);

    for _ in 0..2 {
        let buffer = terminal.get_display_rows(4);
        let returned = buffer.cells.addr();
        // SAFETY: the live buffer owns the three slices until the matching free.
        unsafe {
            let cells = std::slice::from_raw_parts(buffer.cells, buffer.cell_count);
            let bytes = std::slice::from_raw_parts(buffer.clusters_utf8, buffer.clusters_len);
            let rows = std::slice::from_raw_parts(buffer.row_offsets, buffer.row_offsets_len);
            assert_eq!(rows, [0, 4, 7, 10, 10, 11]);
            assert_eq!(bytes, "1234567界éz".as_bytes());
            assert_ne!(cells[7].flags & CELL_FLAG_BOLD, 0);
            assert_eq!(cells[7].cluster_offset, 7);
            assert_eq!(cells[8].continuation, 1);
            assert_eq!(cells[9].cluster_offset, 10);
            assert_eq!(cells[10].cluster_offset, 12);
            chau7_terminal_free_display_rows(Box::into_raw(Box::new(buffer)));
        }
        assert_eq!(returned, address, "fold allocated a second cell grid");
    }
}
