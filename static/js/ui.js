/**
 * UIController - Manages UI updates and rendering
 */
export class UIController {
  constructor() {
    this.elements = {
      initialState: document.getElementById('initial-state'),
      loadingState: document.getElementById('loading-state'),
      emptyState: document.getElementById('empty-state'),
      errorState: document.getElementById('error-state'),
      resultsList: document.getElementById('results-list'),
      resultsCount: document.getElementById('results-count'),
      errorMessage: document.getElementById('error-message'),
    };
  }

  /**
   * Hide all states
   */
  hideAllStates() {
    this.elements.initialState.hidden = true;
    this.elements.loadingState.hidden = true;
    this.elements.emptyState.hidden = true;
    this.elements.errorState.hidden = true;
    this.elements.resultsList.hidden = true;
    this.elements.resultsCount.hidden = true;
  }

  /**
   * Show initial state (before any search)
   */
  showInitialState() {
    this.hideAllStates();
    this.elements.initialState.hidden = false;
  }

  /**
   * Show loading state
   */
  showLoading() {
    this.hideAllStates();
    this.elements.loadingState.hidden = false;
  }

  /**
   * Show error state
   * @param {string} message - Error message to display
   */
  showError(message) {
    this.hideAllStates();
    this.elements.errorMessage.textContent = message;
    this.elements.errorState.hidden = false;
  }

  /**
   * Display search results
   * @param {Object} response - Search response from API
   * @param {string} query - Original search query
   */
  displayResults(response, query) {
    this.hideAllStates();

    if (response.total === 0) {
      this.elements.emptyState.hidden = false;
      return;
    }

    // Render results
    this.elements.resultsList.innerHTML = '';
    response.results.forEach(result => {
      const card = this.renderResultCard(result);
      this.elements.resultsList.appendChild(card);
    });

    // Show results count
    this.elements.resultsCount.innerHTML = `
      Showing <strong>${response.results.length}</strong>
      ${response.results.length === 1 ? 'result' : 'results'}
      ${response.query_time_ms ? `(${response.query_time_ms}ms)` : ''}
    `;

    this.elements.resultsList.hidden = false;
    this.elements.resultsCount.hidden = false;
  }

  /**
   * Render a single result card
   * @param {Object} result - Search result object
   * @returns {HTMLElement} Result card element
   */
  renderResultCard(result) {
    const card = document.createElement('article');
    card.className = 'result-card';

    const { metadata, score, content_preview } = result;

    // Format the score
    const scoreText = (score * 100).toFixed(0);

    // Format the date
    const modifiedDate = this.formatDate(metadata.modified_at);

    // Format file size
    const fileSize = this.formatFileSize(metadata.file_size_bytes);

    // Extract directory path (everything except filename)
    const directoryPath = this.extractDirectoryPath(metadata.relative_path, metadata.file_name);

    card.innerHTML = `
      <div class="result-title-row">
        <svg class="file-icon" width="20" height="20" viewBox="0 0 20 20" fill="none" xmlns="http://www.w3.org/2000/svg">
          <path d="M11 1H3a1 1 0 0 0-1 1v16a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1V7l-7-6z" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
          <path d="M11 1v6h6" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
        </svg>
        <div class="result-path-container">
          <h3 class="result-filename">${metadata.file_name}</h3>
          ${directoryPath ? `<p class="result-directory">${directoryPath}</p>` : ''}
        </div>
        <span class="result-score">${scoreText}%</span>
      </div>
      <div class="result-meta">
        <span class="meta-item">
          <svg class="meta-icon" width="14" height="14" viewBox="0 0 14 14" fill="none" xmlns="http://www.w3.org/2000/svg">
            <rect x="2" y="3" width="10" height="9" rx="1" stroke="currentColor" stroke-width="1.5"/>
            <path d="M2 5h10M4.5 1v2M9.5 1v2" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>
          </svg>
          ${modifiedDate}
        </span>
        <span class="meta-divider">•</span>
        <span class="meta-item">
          <svg class="meta-icon" width="14" height="14" viewBox="0 0 14 14" fill="none" xmlns="http://www.w3.org/2000/svg">
            <path d="M8 1H3a1 1 0 0 0-1 1v10a1 1 0 0 0 1 1h8a1 1 0 0 0 1-1V5L8 1z" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>
          </svg>
          ${fileSize}
        </span>
        ${metadata.file_extension ? `
          <span class="meta-divider">•</span>
          <span class="file-ext-tag">${metadata.file_extension}</span>
        ` : ''}
        ${metadata.line_count ? `
          <span class="meta-divider">•</span>
          <span class="meta-item">${metadata.line_count} lines</span>
        ` : ''}
      </div>
      ${content_preview ? `
        <div class="result-preview"><code>${this.escapeHtml(content_preview)}</code></div>
      ` : ''}
    `;

    // Add click handler (for future: could open file details)
    card.addEventListener('click', () => {
      console.log('Clicked:', metadata.relative_path);
      // Future: Open file details modal or navigate to file
    });

    return card;
  }

  /**
   * Format file size in human-readable format
   * @param {number} bytes - File size in bytes
   * @returns {string} Formatted file size
   */
  formatFileSize(bytes) {
    if (bytes === 0) return '0 B';
    const k = 1024;
    const sizes = ['B', 'KB', 'MB', 'GB'];
    const i = Math.floor(Math.log(bytes) / Math.log(k));
    return Math.round(bytes / Math.pow(k, i) * 10) / 10 + ' ' + sizes[i];
  }

  /**
   * Format ISO date string to readable format
   * @param {string} dateString - ISO 8601 date string
   * @returns {string} Formatted date
   */
  formatDate(dateString) {
    const date = new Date(dateString);
    const now = new Date();
    const diffMs = now - date;
    const diffDays = Math.floor(diffMs / (1000 * 60 * 60 * 24));

    if (diffDays === 0) {
      return 'Today';
    } else if (diffDays === 1) {
      return 'Yesterday';
    } else if (diffDays < 7) {
      return `${diffDays} days ago`;
    } else {
      return date.toLocaleDateString('en-US', {
        year: 'numeric',
        month: 'short',
        day: 'numeric',
      });
    }
  }

  /**
   * Extract directory path from full path and filename
   * @param {string} fullPath - Full relative path
   * @param {string} fileName - File name
   * @returns {string} Directory path without filename
   */
  extractDirectoryPath(fullPath, fileName) {
    // Remove filename from end of path to get directory
    if (fullPath.endsWith(fileName)) {
      const dirPath = fullPath.slice(0, -fileName.length);
      // Remove trailing slash if present
      return dirPath.endsWith('/') ? dirPath.slice(0, -1) : dirPath;
    }
    // Fallback: try to extract directory using path separator
    const lastSlash = fullPath.lastIndexOf('/');
    return lastSlash > 0 ? fullPath.substring(0, lastSlash) : '';
  }

  /**
   * Escape HTML to prevent XSS
   * @param {string} text - Text to escape
   * @returns {string} Escaped text
   */
  escapeHtml(text) {
    const div = document.createElement('div');
    div.textContent = text;
    return div.innerHTML;
  }
}
