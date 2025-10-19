/**
 * SearchController - Manages search logic, debouncing, and request handling
 */
export class SearchController {
  constructor(api, ui) {
    this.api = api;
    this.ui = ui;
    this.debounceTimer = null;
    this.currentRequest = null;
    this.filters = {};
  }

  /**
   * Debounced search - waits for user to stop typing
   * @param {string} query - Search query
   * @param {number} delay - Debounce delay in ms (default: 300)
   */
  debounceSearch(query, delay = 300) {
    // Cancel previous debounce timer
    clearTimeout(this.debounceTimer);

    // Cancel any in-flight requests
    if (this.currentRequest) {
      this.currentRequest.abort();
      this.currentRequest = null;
    }

    // If query is empty, show initial state
    if (!query.trim()) {
      this.ui.showInitialState();
      return;
    }

    // Set new timer
    this.debounceTimer = setTimeout(() => {
      this.performSearch(query);
    }, delay);
  }

  /**
   * Perform the actual search
   * @param {string} query - Search query
   */
  async performSearch(query) {
    if (!query.trim()) {
      this.ui.showInitialState();
      return;
    }

    // Show loading state
    this.ui.showLoading();

    // Create abort controller for this request
    this.currentRequest = new AbortController();

    try {
      const results = await this.api.search(query, {
        filters: this.filters,
        limit: 10,
        signal: this.currentRequest.signal,
      });

      // Display results
      this.ui.displayResults(results, query);

      // Update search status for screen readers
      this.announceResults(results.total);
    } catch (error) {
      // Ignore aborted requests
      if (error.name === 'AbortError') {
        return;
      }

      console.error('Search error:', error);
      this.ui.showError(error.message);
    } finally {
      this.currentRequest = null;
    }
  }

  /**
   * Update filters and re-run search if there's a query
   * @param {Object} filters - Filter values
   */
  updateFilters(filters) {
    this.filters = filters;

    // Get current query from input
    const searchInput = document.getElementById('search-input');
    if (searchInput && searchInput.value.trim()) {
      this.performSearch(searchInput.value);
    }
  }

  /**
   * Clear all filters
   */
  clearFilters() {
    this.filters = {};

    // Clear filter inputs
    document.getElementById('filter-extensions').value = '';
    document.getElementById('filter-date').value = '';
    document.getElementById('filter-path').value = '';

    // Re-run search if there's a query
    const searchInput = document.getElementById('search-input');
    if (searchInput && searchInput.value.trim()) {
      this.performSearch(searchInput.value);
    }
  }

  /**
   * Retry the last search
   */
  retry() {
    const searchInput = document.getElementById('search-input');
    if (searchInput && searchInput.value.trim()) {
      this.performSearch(searchInput.value);
    }
  }

  /**
   * Announce results count to screen readers
   * @param {number} count - Number of results
   */
  announceResults(count) {
    const status = document.getElementById('search-status');
    if (status) {
      if (count === 0) {
        status.textContent = 'No results found';
      } else if (count === 1) {
        status.textContent = '1 result found';
      } else {
        status.textContent = `${count} results found`;
      }
    }
  }
}
