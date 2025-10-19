/**
 * Main Application Entry Point
 * Initializes all components and sets up event listeners
 */

import { SearchAPI } from './api.js';
import { SearchController } from './search.js';
import { UIController } from './ui.js';

// Initialize application when DOM is ready
document.addEventListener('DOMContentLoaded', () => {
  // Initialize components
  const api = new SearchAPI();
  const ui = new UIController();
  const search = new SearchController(api, ui);

  // Get DOM elements
  const searchInput = document.getElementById('search-input');
  const clearButton = document.getElementById('clear-button');
  const filtersToggle = document.getElementById('filters-toggle');
  const filtersPanel = document.getElementById('filters-panel');
  const applyFiltersButton = document.getElementById('apply-filters');
  const clearFiltersButton = document.getElementById('clear-filters');
  const retryButton = document.getElementById('retry-button');

  // ============================================================================
  // Search Input Handling
  // ============================================================================

  searchInput.addEventListener('input', (e) => {
    const query = e.target.value;

    // Show/hide clear button
    clearButton.hidden = !query;

    // Perform debounced search
    search.debounceSearch(query);
  });

  // Clear button
  clearButton.addEventListener('click', () => {
    searchInput.value = '';
    clearButton.hidden = true;
    searchInput.focus();
    ui.showInitialState();
  });

  // ============================================================================
  // Filters Handling
  // ============================================================================

  // Toggle filters panel
  filtersToggle.addEventListener('click', () => {
    const isExpanded = filtersPanel.hidden;
    filtersPanel.hidden = !isExpanded;
    filtersToggle.setAttribute('aria-expanded', isExpanded);
  });

  // Apply filters
  applyFiltersButton.addEventListener('click', () => {
    const filters = collectFilters();
    search.updateFilters(filters);
  });

  // Clear filters
  clearFiltersButton.addEventListener('click', () => {
    search.clearFilters();
  });

  // ============================================================================
  // Error Handling
  // ============================================================================

  retryButton.addEventListener('click', () => {
    search.retry();
  });

  // ============================================================================
  // Keyboard Shortcuts
  // ============================================================================

  document.addEventListener('keydown', (e) => {
    // Focus search box with '/'
    if (e.key === '/' && document.activeElement !== searchInput) {
      e.preventDefault();
      searchInput.focus();
      searchInput.select();
    }

    // Clear search with Escape
    if (e.key === 'Escape' && document.activeElement === searchInput) {
      if (searchInput.value) {
        searchInput.value = '';
        clearButton.hidden = true;
        ui.showInitialState();
      } else {
        searchInput.blur();
      }
    }
  });

  // ============================================================================
  // Helper Functions
  // ============================================================================

  /**
   * Collect filter values from inputs
   * @returns {Object} Filters object
   */
  function collectFilters() {
    const filters = {};

    // File extensions
    const extensionsInput = document.getElementById('filter-extensions').value;
    if (extensionsInput.trim()) {
      filters.extensions = extensionsInput
        .split(',')
        .map(ext => ext.trim())
        .filter(ext => ext.length > 0);
    }

    // Modified after date
    const dateInput = document.getElementById('filter-date').value;
    if (dateInput) {
      // Convert to ISO 8601 format
      filters.modifiedAfter = new Date(dateInput).toISOString();
    }

    // Path pattern
    const pathInput = document.getElementById('filter-path').value;
    if (pathInput.trim()) {
      filters.pathPattern = pathInput.trim();
    }

    return filters;
  }

  // ============================================================================
  // Initial Setup
  // ============================================================================

  // Focus search input on load
  searchInput.focus();

  // Optional: Check API health on startup
  api.healthCheck()
    .then(health => {
      console.log('API Health:', health);
    })
    .catch(error => {
      console.warn('API health check failed:', error);
      // Don't show error to user on initial load, just log it
    });
});
