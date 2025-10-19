/**
 * SearchAPI - Client for interacting with the search endpoint
 */
export class SearchAPI {
  constructor(baseURL = '') {
    this.baseURL = baseURL;
  }

  /**
   * Perform semantic search
   * @param {string} query - Search query text
   * @param {Object} options - Search options
   * @param {Object} options.filters - Optional filters (extensions, date, path)
   * @param {number} options.limit - Maximum results to return (default: 10)
   * @param {AbortSignal} options.signal - AbortController signal for cancellation
   * @returns {Promise<Object>} Search response with results
   */
  async search(query, options = {}) {
    const { filters = {}, limit = 10, signal } = options;

    // Build filters object
    const requestFilters = {};

    if (filters.extensions && filters.extensions.length > 0) {
      requestFilters.file_extension = filters.extensions;
    }

    if (filters.modifiedAfter) {
      requestFilters.modified_after = filters.modifiedAfter;
    }

    if (filters.pathPattern) {
      requestFilters.path_pattern = filters.pathPattern;
    }

    const requestBody = {
      query,
      limit,
      include_binary: false,
    };

    // Only include filters if there are any
    if (Object.keys(requestFilters).length > 0) {
      requestBody.filters = requestFilters;
    }

    const response = await fetch(`${this.baseURL}/search`, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
      },
      body: JSON.stringify(requestBody),
      signal,
    });

    if (!response.ok) {
      const error = await response.json().catch(() => ({}));
      throw new Error(error.error || `Search failed: ${response.statusText}`);
    }

    return await response.json();
  }

  /**
   * Check API health
   * @returns {Promise<Object>} Health status
   */
  async healthCheck() {
    const response = await fetch(`${this.baseURL}/health`);

    if (!response.ok) {
      throw new Error('Health check failed');
    }

    return await response.json();
  }
}
