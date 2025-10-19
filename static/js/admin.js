/**
 * Admin Page - Path Management
 */

class AdminAPI {
  constructor(baseURL = '') {
    this.baseURL = baseURL;
  }

  async getHealth() {
    const response = await fetch(`${this.baseURL}/health`);
    if (!response.ok) {
      throw new Error('Failed to fetch health');
    }
    return await response.json();
  }

  async getStats() {
    const response = await fetch(`${this.baseURL}/stats`);
    if (!response.ok) {
      throw new Error('Failed to fetch stats');
    }
    return await response.json();
  }

  async getPaths() {
    const response = await fetch(`${this.baseURL}/admin/paths`);
    if (!response.ok) {
      throw new Error('Failed to fetch paths');
    }
    return await response.json();
  }

  async addPath(path, label) {
    const response = await fetch(`${this.baseURL}/admin/paths`, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
      },
      body: JSON.stringify({ path, label }),
    });

    if (!response.ok) {
      const error = await response.json().catch(() => ({}));
      throw new Error(error.error || 'Failed to add path');
    }

    return await response.json();
  }

  async indexPath(pathId) {
    const response = await fetch(`${this.baseURL}/admin/paths/${pathId}/index`, {
      method: 'POST',
    });

    if (!response.ok) {
      const error = await response.json().catch(() => ({}));
      throw new Error(error.error || 'Failed to start indexing');
    }

    return await response.json();
  }

  async flushQdrant() {
    const response = await fetch(`${this.baseURL}/admin/qdrant/flush`, {
      method: 'DELETE',
    });

    if (!response.ok) {
      const error = await response.json().catch(() => ({}));
      throw new Error(error.error || 'Failed to flush Qdrant');
    }

    return await response.json();
  }

  async getGitignore(pathId) {
    const response = await fetch(`${this.baseURL}/admin/paths/${pathId}/gitignore`);

    if (!response.ok) {
      const error = await response.json().catch(() => ({}));
      throw new Error(error.error || 'Failed to fetch .gitignore');
    }

    return await response.json();
  }

  async addGitignorePattern(pathId, pattern) {
    const response = await fetch(`${this.baseURL}/admin/paths/${pathId}/gitignore`, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
      },
      body: JSON.stringify({ pattern }),
    });

    if (!response.ok) {
      const error = await response.json().catch(() => ({}));
      throw new Error(error.error || 'Failed to add pattern');
    }

    return await response.json();
  }

  async getConfig() {
    const response = await fetch(`${this.baseURL}/admin/config`);
    if (!response.ok) {
      throw new Error('Failed to fetch configuration');
    }
    return await response.json();
  }

  async updateConfig(config) {
    const response = await fetch(`${this.baseURL}/admin/config`, {
      method: 'PATCH',
      headers: {
        'Content-Type': 'application/json',
      },
      body: JSON.stringify(config),
    });

    if (!response.ok) {
      const error = await response.json().catch(() => ({}));
      throw new Error(error.error || 'Failed to update configuration');
    }

    return await response.json();
  }
}

class AdminUI {
  constructor() {
    this.tbody = document.getElementById('paths-tbody');
    this.statusMessage = document.getElementById('status-message');
    this.gitignoreSection = document.getElementById('gitignore-section');
    this.pathSelector = document.getElementById('path-selector');
    this.gitignorePatterns = document.getElementById('gitignore-patterns');
  }

  updatePathSelector(paths) {
    // Clear existing options except the first one
    this.pathSelector.innerHTML = '<option value="">-- Select a path --</option>';

    // Add path options
    paths.forEach(path => {
      const option = document.createElement('option');
      option.value = path.id;
      option.textContent = path.label;
      this.pathSelector.appendChild(option);
    });

    // Show/hide gitignore section based on whether there are paths
    if (paths.length > 0) {
      this.gitignoreSection.hidden = false;
    } else {
      this.gitignoreSection.hidden = true;
    }
  }

  renderGitignorePatterns(patterns) {
    if (patterns.length === 0) {
      this.gitignorePatterns.innerHTML = '<p style="color: var(--text-tertiary);">No .gitignore patterns found for this path</p>';
      return;
    }

    this.gitignorePatterns.innerHTML = '<ul style="list-style: disc; padding-left: var(--spacing-lg); margin: 0;">' +
      patterns.map(p => `<li style="margin-bottom: var(--spacing-xs);">${this.escapeHtml(p)}</li>`).join('') +
      '</ul>';
  }

  renderPaths(paths) {
    if (paths.length === 0) {
      this.tbody.innerHTML = '<tr><td colspan="5" class="empty-table">No paths added yet. Add a path above to get started.</td></tr>';
      return;
    }

    this.tbody.innerHTML = paths.map(path => `
      <tr>
        <td><strong>${this.escapeHtml(path.label)}</strong></td>
        <td class="path-cell">${this.escapeHtml(path.path)}</td>
        <td>${this.renderStatus(path.status)}</td>
        <td>${path.file_count}</td>
        <td class="actions-cell">
          <button
            class="btn-primary btn-small"
            onclick="window.adminController.indexPath('${path.id}')"
            ${path.status.type === 'Indexing' ? 'disabled' : ''}
          >
            ${path.status.type === 'Indexing' ? 'Indexing...' : 'Index'}
          </button>
        </td>
      </tr>
    `).join('');
  }

  renderStatus(status) {
    const type = status.type || status;
    switch (type) {
      case 'Active':
        return '<span class="status-badge status-active">Active</span>';
      case 'Indexing':
        return '<span class="status-badge status-indexing">Indexing...</span>';
      case 'Paused':
        return '<span class="status-badge">Paused</span>';
      case 'Error':
        return `<span class="status-badge status-error" title="${status.message || 'Error'}">Error</span>`;
      default:
        return '<span class="status-badge">Unknown</span>';
    }
  }

  showSuccess(message) {
    this.statusMessage.style.display = 'block';
    this.statusMessage.style.padding = 'var(--spacing-md)';
    this.statusMessage.style.background = 'var(--success)';
    this.statusMessage.style.color = 'white';
    this.statusMessage.style.borderRadius = 'var(--radius-md)';
    this.statusMessage.textContent = message;

    setTimeout(() => {
      this.statusMessage.style.display = 'none';
    }, 3000);
  }

  showError(message) {
    this.statusMessage.style.display = 'block';
    this.statusMessage.style.padding = 'var(--spacing-md)';
    this.statusMessage.style.background = 'var(--error)';
    this.statusMessage.style.color = 'white';
    this.statusMessage.style.borderRadius = 'var(--radius-md)';
    this.statusMessage.textContent = message;
  }

  escapeHtml(text) {
    const div = document.createElement('div');
    div.textContent = text;
    return div.innerHTML;
  }
}

class AdminController {
  constructor(api, ui) {
    this.api = api;
    this.ui = ui;
  }

  async loadDashboard() {
    try {
      const [health, stats, paths] = await Promise.all([
        this.api.getHealth(),
        this.api.getStats(),
        this.api.getPaths(),
      ]);

      // Update stat cards
      document.getElementById('stat-total-files').textContent = health.indexed_files_count;
      document.getElementById('stat-paths').textContent = paths.paths.length;
      document.getElementById('stat-collection').textContent = stats.collection_name;

      // Update status indicators
      const qdrantIndicator = document.getElementById('qdrant-indicator');
      const qdrantStatus = document.getElementById('qdrant-status');
      if (health.qdrant_connected) {
        qdrantIndicator.className = 'status-indicator connected';
        qdrantStatus.textContent = 'Connected';
        qdrantStatus.style.color = 'var(--success)';
      } else {
        qdrantIndicator.className = 'status-indicator disconnected';
        qdrantStatus.textContent = 'Disconnected';
        qdrantStatus.style.color = 'var(--error)';
      }

      const ollamaIndicator = document.getElementById('ollama-indicator');
      const ollamaStatus = document.getElementById('ollama-status');
      if (health.ollama_connected) {
        ollamaIndicator.className = 'status-indicator connected';
        ollamaStatus.textContent = 'Connected';
        ollamaStatus.style.color = 'var(--success)';
      } else {
        ollamaIndicator.className = 'status-indicator disconnected';
        ollamaStatus.textContent = 'Disconnected';
        ollamaStatus.style.color = 'var(--error)';
      }
    } catch (error) {
      console.error('Failed to load dashboard:', error);
      this.ui.showError('Failed to load dashboard data: ' + error.message);
    }
  }

  async loadPaths() {
    try {
      const response = await this.api.getPaths();
      this.ui.renderPaths(response.paths);
      this.ui.updatePathSelector(response.paths);
    } catch (error) {
      console.error('Failed to load paths:', error);
      this.ui.showError('Failed to load paths: ' + error.message);
    }
  }

  async loadGitignore(pathId) {
    if (!pathId) {
      this.ui.gitignorePatterns.innerHTML = '<p style="color: var(--text-tertiary);">Select a path to view its .gitignore patterns</p>';
      document.getElementById('add-pattern-button').disabled = true;
      return;
    }

    try {
      const response = await this.api.getGitignore(pathId);
      this.ui.renderGitignorePatterns(response.patterns);
      document.getElementById('add-pattern-button').disabled = false;
      this.currentPathId = pathId;
    } catch (error) {
      console.error('Failed to load .gitignore:', error);
      this.ui.showError('Failed to load .gitignore: ' + error.message);
    }
  }

  async addGitignorePattern(pattern) {
    if (!this.currentPathId) {
      this.ui.showError('Please select a path first');
      return false;
    }

    if (!pattern.trim()) {
      this.ui.showError('Pattern cannot be empty');
      return false;
    }

    try {
      await this.api.addGitignorePattern(this.currentPathId, pattern);
      this.ui.showSuccess(`Added pattern: ${pattern}`);

      // Reload .gitignore to show updated list
      await this.loadGitignore(this.currentPathId);
      return true;
    } catch (error) {
      console.error('Failed to add pattern:', error);
      this.ui.showError('Failed to add pattern: ' + error.message);
      return false;
    }
  }

  async addPath(path, label) {
    try {
      await this.api.addPath(path, label);
      this.ui.showSuccess(`Path "${label}" added successfully`);
      await this.loadPaths();
      return true;
    } catch (error) {
      console.error('Failed to add path:', error);
      this.ui.showError('Failed to add path: ' + error.message);
      return false;
    }
  }

  async indexPath(pathId) {
    try {
      const response = await this.api.indexPath(pathId);
      this.ui.showSuccess(response.message);

      // Refresh paths to show updated status
      await this.loadPaths();

      // Poll for completion (simple approach)
      this.pollPathStatus(pathId);
    } catch (error) {
      console.error('Failed to start indexing:', error);
      this.ui.showError('Failed to start indexing: ' + error.message);
    }
  }

  async pollPathStatus(pathId, attempts = 0) {
    // Poll every 2 seconds, max 30 times (1 minute)
    if (attempts >= 30) {
      return;
    }

    setTimeout(async () => {
      await this.loadPaths();
      this.pollPathStatus(pathId, attempts + 1);
    }, 2000);
  }

  async flushQdrant() {
    // Confirmation dialog
    const confirmed = confirm(
      '⚠️ WARNING: This will permanently delete ALL indexed data from Qdrant.\n\n' +
      'This action cannot be undone.\n\n' +
      'Are you sure you want to continue?'
    );

    if (!confirmed) {
      return;
    }

    try {
      const response = await this.api.flushQdrant();
      this.ui.showSuccess(`Successfully deleted ${response.points_deleted} points from Qdrant`);

      // Refresh paths to show reset file counts
      await this.loadPaths();
    } catch (error) {
      console.error('Failed to flush Qdrant:', error);
      this.ui.showError('Failed to flush Qdrant: ' + error.message);
    }
  }

  async loadConfig() {
    try {
      const config = await this.api.getConfig();

      // Populate search settings
      document.getElementById('max-lines').value = config.search.max_lines_to_index;
      document.getElementById('max-lines-value').value = config.search.max_lines_to_index;

      document.getElementById('semantic-weight').value = config.search.hybrid_semantic_weight;
      document.getElementById('semantic-percent').textContent = Math.round(config.search.hybrid_semantic_weight * 100) + '%';

      document.getElementById('keyword-weight').value = config.search.hybrid_keyword_weight;
      document.getElementById('keyword-percent').textContent = Math.round(config.search.hybrid_keyword_weight * 100) + '%';

      document.getElementById('filename-weight').value = config.search.keyword_filename_weight;
      document.getElementById('path-weight').value = config.search.keyword_path_weight;
      document.getElementById('content-weight').value = config.search.keyword_content_weight;

      // Populate performance settings
      document.getElementById('batch-size').value = config.performance.indexing_batch_size;
      document.getElementById('concurrent-limit').value = config.performance.concurrent_processing_limit;
      document.getElementById('retry-attempts').value = config.performance.ollama_retry_attempts;
    } catch (error) {
      console.error('Failed to load config:', error);
      this.ui.showError('Failed to load configuration: ' + error.message);
    }
  }

  async saveConfig() {
    try {
      const config = {
        search: {
          max_lines_to_index: parseInt(document.getElementById('max-lines-value').value),
          hybrid_semantic_weight: parseFloat(document.getElementById('semantic-weight').value),
          hybrid_keyword_weight: parseFloat(document.getElementById('keyword-weight').value),
          keyword_filename_weight: parseFloat(document.getElementById('filename-weight').value),
          keyword_path_weight: parseFloat(document.getElementById('path-weight').value),
          keyword_content_weight: parseFloat(document.getElementById('content-weight').value),
          default_search_limit: 10,
        },
        performance: {
          indexing_batch_size: parseInt(document.getElementById('batch-size').value),
          concurrent_processing_limit: parseInt(document.getElementById('concurrent-limit').value),
          ollama_retry_attempts: parseInt(document.getElementById('retry-attempts').value),
        },
      };

      await this.api.updateConfig(config);
      this.ui.showSuccess('Configuration saved successfully!');
    } catch (error) {
      console.error('Failed to save config:', error);
      this.ui.showError('Failed to save configuration: ' + error.message);
    }
  }

  resetConfigToDefaults() {
    document.getElementById('max-lines').value = 100;
    document.getElementById('max-lines-value').value = 100;
    document.getElementById('semantic-weight').value = 0.6;
    document.getElementById('semantic-percent').textContent = '60%';
    document.getElementById('keyword-weight').value = 0.4;
    document.getElementById('keyword-percent').textContent = '40%';
    document.getElementById('filename-weight').value = 3.0;
    document.getElementById('path-weight').value = 1.5;
    document.getElementById('content-weight').value = 0.5;
    document.getElementById('batch-size').value = 100;
    document.getElementById('concurrent-limit').value = 10;
    document.getElementById('retry-attempts').value = 3;
  }
}

// Initialize on page load
document.addEventListener('DOMContentLoaded', () => {
  const api = new AdminAPI();
  const ui = new AdminUI();
  const controller = new AdminController(api, ui);

  // Make controller globally accessible for inline onclick handlers
  window.adminController = controller;

  // Tab switching logic
  const tabButtons = document.querySelectorAll('.tab-button');
  const tabPanels = document.querySelectorAll('.tab-panel');

  tabButtons.forEach(button => {
    button.addEventListener('click', () => {
      const tabName = button.getAttribute('data-tab');

      // Remove active class from all tabs and panels
      tabButtons.forEach(btn => btn.classList.remove('active'));
      tabPanels.forEach(panel => panel.classList.remove('active'));

      // Add active class to clicked tab and corresponding panel
      button.classList.add('active');
      document.getElementById(`${tabName}-panel`).classList.add('active');

      // Load data for specific tabs
      if (tabName === 'dashboard') {
        controller.loadDashboard();
      } else if (tabName === 'index-paths') {
        controller.loadPaths();
      } else if (tabName === 'settings') {
        controller.loadConfig();
      }
    });
  });

  // Load dashboard on startup (default tab)
  controller.loadDashboard();
  controller.loadPaths(); // Pre-load paths for tab switching

  // Handle form submission
  const form = document.getElementById('add-path-form');
  form.addEventListener('submit', async (e) => {
    e.preventDefault();

    const pathInput = document.getElementById('path-input');
    const labelInput = document.getElementById('label-input');

    const success = await controller.addPath(
      pathInput.value,
      labelInput.value
    );

    if (success) {
      pathInput.value = '';
      labelInput.value = '';
    }
  });

  // Handle flush button
  const flushButton = document.getElementById('flush-button');
  flushButton.addEventListener('click', async () => {
    await controller.flushQdrant();
  });

  // Handle path selector change for .gitignore
  const pathSelector = document.getElementById('path-selector');
  pathSelector.addEventListener('change', async (e) => {
    await controller.loadGitignore(e.target.value);
  });

  // Handle add gitignore pattern
  const addPatternButton = document.getElementById('add-pattern-button');
  const newPatternInput = document.getElementById('new-pattern-input');

  addPatternButton.addEventListener('click', async () => {
    const pattern = newPatternInput.value;
    const success = await controller.addGitignorePattern(pattern);

    if (success) {
      newPatternInput.value = '';
    }
  });

  // Allow Enter key to add pattern
  newPatternInput.addEventListener('keypress', async (e) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      const pattern = newPatternInput.value;
      const success = await controller.addGitignorePattern(pattern);

      if (success) {
        newPatternInput.value = '';
      }
    }
  });

  // Settings tab event handlers
  const maxLinesSlider = document.getElementById('max-lines');
  const maxLinesValue = document.getElementById('max-lines-value');
  const semanticWeight = document.getElementById('semantic-weight');
  const semanticPercent = document.getElementById('semantic-percent');
  const keywordWeight = document.getElementById('keyword-weight');
  const keywordPercent = document.getElementById('keyword-percent');

  // Sync max lines slider and input
  maxLinesSlider.addEventListener('input', (e) => {
    maxLinesValue.value = e.target.value;
  });
  maxLinesValue.addEventListener('input', (e) => {
    maxLinesSlider.value = e.target.value;
  });

  // Sync semantic weight slider and percentage
  semanticWeight.addEventListener('input', (e) => {
    semanticPercent.textContent = Math.round(e.target.value * 100) + '%';
  });

  // Sync keyword weight slider and percentage
  keywordWeight.addEventListener('input', (e) => {
    keywordPercent.textContent = Math.round(e.target.value * 100) + '%';
  });

  // Handle settings form submission
  const settingsForm = document.getElementById('settings-form');
  settingsForm.addEventListener('submit', async (e) => {
    e.preventDefault();
    await controller.saveConfig();
  });

  // Handle reset to defaults
  const resetConfigButton = document.getElementById('reset-config-button');
  resetConfigButton.addEventListener('click', () => {
    const confirmed = confirm('Are you sure you want to reset all settings to default values?');
    if (confirmed) {
      controller.resetConfigToDefaults();
    }
  });
});
