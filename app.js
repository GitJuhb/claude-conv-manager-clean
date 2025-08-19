// Unified Dashboard Controller
class UnifiedDashboard {
    constructor() {
        this.currentView = 'conversations';
        // Use the current port from the window location
        this.backendUrl = window.location.origin;
        this.cliUrl = 'http://localhost:3001'; // CLI analytics server
        
        this.init();
    }

    init() {
        this.setupNavigation();
        this.setupThemeToggle();
        this.checkServiceStatus();
        this.loadInitialView();
        
        // Check status every 30 seconds
        setInterval(() => this.checkServiceStatus(), 30000);
    }

    setupThemeToggle() {
        const themeToggle = document.getElementById('theme-toggle');
        const sunIcon = themeToggle.querySelector('.sun-icon');
        const moonIcon = themeToggle.querySelector('.moon-icon');
        
        // Check for saved theme preference or default to light mode
        const currentTheme = localStorage.getItem('theme') || 'light';
        document.documentElement.setAttribute('data-theme', currentTheme);
        
        // Update icon visibility
        if (currentTheme === 'dark') {
            sunIcon.style.display = 'none';
            moonIcon.style.display = 'block';
        }
        
        themeToggle.addEventListener('click', () => {
            const currentTheme = document.documentElement.getAttribute('data-theme');
            const newTheme = currentTheme === 'dark' ? 'light' : 'dark';
            
            document.documentElement.setAttribute('data-theme', newTheme);
            localStorage.setItem('theme', newTheme);
            
            // Toggle icons
            if (newTheme === 'dark') {
                sunIcon.style.display = 'none';
                moonIcon.style.display = 'block';
            } else {
                sunIcon.style.display = 'block';
                moonIcon.style.display = 'none';
            }
            
            // Update all iframe themes
            const iframes = document.querySelectorAll('iframe');
            iframes.forEach(iframe => {
                if (iframe.contentWindow) {
                    iframe.contentWindow.postMessage({ type: 'theme-change', theme: newTheme }, '*');
                }
            });
        });
    }

    setupNavigation() {
        const navButtons = document.querySelectorAll('.nav-btn');
        navButtons.forEach(btn => {
            btn.addEventListener('click', (e) => {
                const view = e.target.dataset.view;
                this.switchView(view);
            });
        });

        // Setup action buttons
        const runHealthCheckBtn = document.getElementById('run-health-check');
        if (runHealthCheckBtn) {
            runHealthCheckBtn.addEventListener('click', () => this.runHealthCheck());
        }
    }

    switchView(view) {
        // Update navigation
        document.querySelectorAll('.nav-btn').forEach(btn => {
            btn.classList.toggle('active', btn.dataset.view === view);
        });

        // Update view containers
        document.querySelectorAll('.view-container').forEach(container => {
            container.classList.toggle('active', container.id === `${view}-view`);
        });

        this.currentView = view;

        // Load view-specific data
        switch(view) {
            case 'analytics':
                this.loadAnalytics();
                break;
            case 'health':
                this.loadHealthStatus();
                break;
        }
    }

    async checkServiceStatus() {
        // Check backend status
        try {
            const response = await fetch(`${this.backendUrl}/api/stats`);
            if (response.ok) {
                this.updateStatus('backend', 'online');
            } else {
                this.updateStatus('backend', 'offline');
            }
        } catch (error) {
            this.updateStatus('backend', 'offline');
        }

        // Check CLI/Analytics status
        try {
            const response = await fetch(`${this.cliUrl}/api/status`);
            if (response.ok) {
                this.updateStatus('cli', 'online');
            } else {
                this.updateStatus('cli', 'offline');
            }
        } catch (error) {
            this.updateStatus('cli', 'offline');
        }
    }

    updateStatus(service, status) {
        const statusElement = document.querySelector(`#${service}-status .status`);
        if (statusElement) {
            statusElement.textContent = status.charAt(0).toUpperCase() + status.slice(1);
            statusElement.className = `status ${status}`;
        }
    }

    loadInitialView() {
        // Load conversation view by default (handled by iframe)
    }

    async loadAnalytics() {
        try {
            // Use our Rust backend analytics endpoint
            const response = await fetch(`${this.backendUrl}/api/analytics`);
            if (response.ok) {
                const data = await response.json();
                this.updateAnalyticsDisplay(data);
            }
        } catch (error) {
            console.error('Failed to load analytics:', error);
            // Fallback to showing basic stats
            this.loadBasicStats();
        }
    }

    updateAnalyticsDisplay(data) {
        // Update analytics stats
        const statsGrid = document.querySelector('#analytics-view .stats-grid');
        if (statsGrid && data) {
            // Update the stat cards with real data
            const statCards = statsGrid.querySelectorAll('.stat-card');
            
            // Sessions/Conversations
            if (statCards[0]) {
                statCards[0].querySelector('.stat-value').textContent = data.total_conversations || '0';
            }
            
            // Commands Used
            if (statCards[1] && data.command_frequency) {
                const totalCommands = data.command_frequency.reduce((sum, [_, count]) => sum + count, 0);
                statCards[1].querySelector('.stat-value').textContent = totalCommands;
            }
            
            // Active Projects
            if (statCards[2]) {
                statCards[2].querySelector('.stat-value').textContent = data.active_projects || '0';
            }
            
            // Tool Usage
            if (statCards[3] && data.tool_frequency) {
                const totalTools = data.tool_frequency.reduce((sum, [_, count]) => sum + count, 0);
                statCards[3].querySelector('.stat-value').textContent = totalTools;
            }
        }

        // Display top commands with clickable items
        if (data.command_frequency) {
            const topCommandsEl = document.getElementById('top-commands');
            if (topCommandsEl) {
                const topCommands = data.command_frequency.slice(0, 10);
                const maxCount = Math.max(...topCommands.map(([_, count]) => count));
                topCommandsEl.innerHTML = topCommands.map(([cmd, count]) => 
                    `<div class="analytics-item clickable" onclick="dashboard.showCommandConversations('${cmd}')" style="cursor: pointer;">
                        <span class="item-name">${cmd}</span>
                        <div class="item-bar" style="display: flex; align-items: center; gap: 10px;">
                            <div class="bar-container" style="flex: 1; height: 20px; background: rgba(0, 255, 255, 0.1); border-radius: 4px; overflow: hidden;">
                                <div class="bar-fill" style="width: ${(count / maxCount) * 100}%; height: 100%; background: var(--neon-cyan); transition: width 0.3s ease;"></div>
                            </div>
                            <span class="item-value">${count} uses</span>
                        </div>
                    </div>`
                ).join('') || '<p>No commands detected yet</p>';
            }
        }

        // Display framework usage as pie chart
        if (data.framework_usage && data.framework_usage.length > 0) {
            const frameworkEl = document.getElementById('framework-usage');
            if (frameworkEl) {
                frameworkEl.innerHTML = `
                    <h4 style="margin-bottom: 15px;">Framework Distribution</h4>
                    ${this.generatePieChart(data.framework_usage, 250)}
                `;
            }
        }

        // Display daily activity with chart
        if (data.daily_activity && data.daily_activity.length > 0) {
            const activityEl = document.getElementById('daily-activity');
            if (activityEl) {
                const recentActivity = data.daily_activity.slice(-7);
                const maxConversations = Math.max(...recentActivity.map(d => d.conversations));
                const maxCost = Math.max(...recentActivity.map(d => d.cost));
                
                // Create chart
                let chartHtml = '<div class="activity-chart card" style="height: 200px; position: relative; margin-bottom: 20px; padding: 20px;">';
                
                // Y-axis labels
                chartHtml += '<div style="position: absolute; left: 10px; top: 20px; height: calc(100% - 40px); display: flex; flex-direction: column; justify-content: space-between; font-size: 11px; color: var(--text-secondary);">';
                for (let i = 4; i >= 0; i--) {
                    const value = Math.round((maxConversations / 4) * i);
                    chartHtml += `<span>${value}</span>`;
                }
                chartHtml += '</div>';
                
                // Chart bars
                chartHtml += '<div style="height: calc(100% - 40px); margin-left: 30px; display: flex; align-items: flex-end; gap: 5px; border-left: 1px solid var(--border-color); border-bottom: 1px solid var(--border-color); padding: 10px;">';
                recentActivity.forEach(day => {
                    const height = maxConversations > 0 ? (day.conversations / maxConversations) * 100 : 0;
                    const costHeight = maxCost > 0 ? (day.cost / maxCost) * 100 : 0;
                    const date = new Date(day.date);
                    const dateStr = `${date.getMonth() + 1}/${date.getDate()}`;
                    
                    chartHtml += `
                        <div style="flex: 1; position: relative; height: 100%;" class="clickable" onclick="dashboard.showDayConversations('${day.date}')">
                            <div style="position: absolute; bottom: 0; width: 45%; left: 0; height: ${height}%; background: var(--accent-primary); opacity: 0.8; border-radius: 4px 4px 0 0; cursor: pointer;" title="${day.conversations} conversations"></div>
                            <div style="position: absolute; bottom: 0; width: 45%; right: 0; height: ${costHeight}%; background: var(--warning); opacity: 0.8; border-radius: 4px 4px 0 0; cursor: pointer;" title="$${day.cost.toFixed(2)}"></div>
                            <div style="position: absolute; bottom: -20px; width: 100%; text-align: center; font-size: 10px; color: var(--text-secondary);">${dateStr}</div>
                        </div>
                    `;
                });
                chartHtml += '</div>';
                
                // Legend
                chartHtml += '</div>';
                chartHtml += '<div style="display: flex; gap: 20px; justify-content: center; font-size: 12px; margin-top: 25px;">';
                chartHtml += '<span><span style="display: inline-block; width: 12px; height: 12px; background: var(--accent-primary); margin-right: 5px; border-radius: 2px;"></span>Conversations</span>';
                chartHtml += '<span><span style="display: inline-block; width: 12px; height: 12px; background: var(--warning); margin-right: 5px; border-radius: 2px;"></span>Cost</span>';
                chartHtml += '</div>';
                
                activityEl.innerHTML = chartHtml;
            }
        }

        // Display cost analysis
        this.loadCostAnalysis();
    }

    async loadCostAnalysis() {
        try {
            const response = await fetch(`${this.backendUrl}/api/usage`);
            if (response.ok) {
                const usage = await response.json();
                const costEl = document.getElementById('cost-analysis');
                if (costEl) {
                    let html = `<div class="cost-summary">
                        <p>Total Cost: <strong>$${usage.total_cost.toFixed(2)}</strong></p>
                        <p>Total Tokens: <strong>${usage.total_tokens.toLocaleString()}</strong></p>
                    </div>`;
                    
                    if (usage.project_costs && usage.project_costs.length > 0) {
                        html += '<h4 style="margin: 20px 0 15px;">Cost Distribution by Project</h4>';
                        // Convert to format for pie chart
                        const costData = usage.project_costs.map(p => [p.project, p.cost]);
                        html += this.generatePieChart(costData, 250);
                    }
                    
                    costEl.innerHTML = html;
                }
            }
        } catch (error) {
            console.error('Failed to load cost analysis:', error);
        }
    }

    async loadBasicStats() {
        try {
            const response = await fetch(`${this.backendUrl}/api/stats`);
            if (response.ok) {
                const stats = await response.json();
                const statsGrid = document.querySelector('.stats-grid');
                if (statsGrid) {
                    const statCards = statsGrid.querySelectorAll('.stat-card');
                    if (statCards[0]) {
                        statCards[0].querySelector('.stat-value').textContent = stats.total_conversations || '0';
                    }
                    if (statCards[2]) {
                        statCards[2].querySelector('.stat-value').textContent = stats.projects_count || '0';
                    }
                    if (statCards[3]) {
                        statCards[3].querySelector('.stat-value').textContent = stats.total_tools || '0';
                    }
                }
            }
        } catch (error) {
            console.error('Failed to load basic stats:', error);
        }
    }


    async loadHealthStatus() {
        const healthResults = document.getElementById('health-results');
        healthResults.innerHTML = '<p>Ready to run health check.</p>';
    }

    async runHealthCheck() {
        const healthResults = document.getElementById('health-results');
        healthResults.innerHTML = '<p>Running health check...</p>';

        try {
            // This would call the CLI health check endpoint
            const response = await fetch(`${this.cliUrl}/api/health-check`);
            if (response.ok) {
                const results = await response.json();
                this.displayHealthResults(results);
            } else {
                healthResults.innerHTML = '<p>Health check service not available. Please ensure the CLI service is running.</p>';
            }
        } catch (error) {
            healthResults.innerHTML = `
                <p>Health check failed. Please ensure the CLI service is running.</p>
                <p>You can start it with: <code>cd cli && npm start</code></p>
            `;
        }
    }

    displayHealthResults(results) {
        const healthResults = document.getElementById('health-results');
        healthResults.innerHTML = `
            <h3>Health Check Results</h3>
            <pre>${JSON.stringify(results, null, 2)}</pre>
        `;
    }

    // Pie chart generator
    generatePieChart(data, size = 200, colors = null) {
        const total = data.reduce((sum, [_, value]) => sum + value, 0);
        if (total === 0) return '';
        
        const defaultColors = [
            'var(--accent-primary)', 'var(--success)', 'var(--warning)', 
            'var(--danger)', 'var(--info)', '#6f42c1', '#fd7e14', '#20c997',
            '#6610f2', '#e83e8c'
        ];
        const chartColors = colors || defaultColors;
        
        let currentAngle = -90; // Start at top
        const centerX = size / 2;
        const centerY = size / 2;
        const radius = size / 2 - 10;
        
        let svgPaths = '';
        let legendItems = '';
        
        data.slice(0, 8).forEach(([label, value], index) => {
            const percentage = (value / total) * 100;
            const angle = (percentage / 100) * 360;
            
            if (percentage > 0) {
                const startAngle = currentAngle;
                const endAngle = currentAngle + angle;
                
                const startX = centerX + radius * Math.cos(startAngle * Math.PI / 180);
                const startY = centerY + radius * Math.sin(startAngle * Math.PI / 180);
                const endX = centerX + radius * Math.cos(endAngle * Math.PI / 180);
                const endY = centerY + radius * Math.sin(endAngle * Math.PI / 180);
                
                const largeArcFlag = angle > 180 ? 1 : 0;
                
                const pathData = [
                    `M ${centerX} ${centerY}`,
                    `L ${startX} ${startY}`,
                    `A ${radius} ${radius} 0 ${largeArcFlag} 1 ${endX} ${endY}`,
                    'Z'
                ].join(' ');
                
                const color = chartColors[index % chartColors.length];
                svgPaths += `<path d="${pathData}" fill="${color}" stroke="var(--bg-card)" stroke-width="2" 
                    class="pie-slice" data-label="${label}" data-value="${value}" data-percentage="${percentage.toFixed(1)}"
                    style="cursor: pointer; transition: all 0.3s ease;"
                    onmouseover="this.style.transform='scale(1.05)'; this.style.filter='brightness(1.2)'"
                    onmouseout="this.style.transform='scale(1)'; this.style.filter='brightness(1)'"
                    onclick="dashboard.handlePieClick('${label}', '${value}')"/>`;
                
                // Legend item
                legendItems += `
                    <div style="display: flex; align-items: center; gap: 8px; font-size: 12px; cursor: pointer;"
                         onclick="dashboard.handlePieClick('${label}', '${value}')">
                        <div style="width: 12px; height: 12px; background: ${color}; border-radius: 2px;"></div>
                        <span>${label}: ${percentage.toFixed(1)}%</span>
                    </div>
                `;
                
                currentAngle = endAngle;
            }
        });
        
        // Add "Others" if there are more items
        if (data.length > 8) {
            const othersValue = data.slice(8).reduce((sum, [_, value]) => sum + value, 0);
            const othersPercentage = (othersValue / total) * 100;
            const angle = (othersPercentage / 100) * 360;
            
            const startAngle = currentAngle;
            const endAngle = currentAngle + angle;
            
            const startX = centerX + radius * Math.cos(startAngle * Math.PI / 180);
            const startY = centerY + radius * Math.sin(startAngle * Math.PI / 180);
            const endX = centerX + radius * Math.cos(endAngle * Math.PI / 180);
            const endY = centerY + radius * Math.sin(endAngle * Math.PI / 180);
            
            const largeArcFlag = angle > 180 ? 1 : 0;
            
            const pathData = [
                `M ${centerX} ${centerY}`,
                `L ${startX} ${startY}`,
                `A ${radius} ${radius} 0 ${largeArcFlag} 1 ${endX} ${endY}`,
                'Z'
            ].join(' ');
            
            svgPaths += `<path d="${pathData}" fill="#666" stroke="var(--bg-card)" stroke-width="2" 
                class="pie-slice" data-label="Others" data-value="${othersValue}" data-percentage="${othersPercentage.toFixed(1)}"
                style="cursor: pointer; transition: all 0.3s ease;"
                onmouseover="this.style.transform='scale(1.05)'; this.style.filter='brightness(1.2)'"
                onmouseout="this.style.transform='scale(1)'; this.style.filter='brightness(1)'"
                onclick="dashboard.showOthersBreakdown(${JSON.stringify(data.slice(8)).replace(/"/g, '&quot;')})"/>`;
            
            legendItems += `
                <div style="display: flex; align-items: center; gap: 8px; font-size: 12px;">
                    <div style="width: 12px; height: 12px; background: #666; border-radius: 2px;"></div>
                    <span>Others: ${othersPercentage.toFixed(1)}%</span>
                </div>
            `;
        }
        
        return `
            <div style="display: flex; gap: 30px; align-items: center;">
                <svg width="${size}" height="${size}" style="filter: drop-shadow(0 0 10px rgba(0, 255, 255, 0.3));">
                    ${svgPaths}
                    <text x="${centerX}" y="${centerY}" text-anchor="middle" dominant-baseline="middle" 
                          style="font-size: 24px; font-weight: bold; fill: var(--text-primary); pointer-events: none;">
                        ${total}
                    </text>
                </svg>
                <div style="display: flex; flex-direction: column; gap: 5px;">
                    ${legendItems}
                </div>
            </div>
        `;
    }

    handlePieClick(label, value) {
        // Determine what type of data this is and show appropriate conversations
        if (label.includes('.')) {
            // Likely a framework
            this.showFrameworkConversations(label);
        } else if (label.length <= 20) {
            // Likely a command
            this.showCommandConversations(label);
        } else {
            // Likely a project
            this.showProjectConversations(label);
        }
    }

    showOthersBreakdown(othersData) {
        const formatted = othersData.map(([label, value]) => `${label}: ${value}`).join('\n');
        alert(`Other items:\n\n${formatted}`);
    }

    // Analytics interaction methods
    async showCommandConversations(command) {
        const response = await fetch(`${this.backendUrl}/api/search?q=${encodeURIComponent('command:' + command)}`);
        if (response.ok) {
            const conversations = await response.json();
            this.showConversationsList(conversations, `Conversations using command: ${command}`);
        }
    }

    async showFrameworkConversations(framework) {
        const response = await fetch(`${this.backendUrl}/api/search?q=${encodeURIComponent(framework)}`);
        if (response.ok) {
            const conversations = await response.json();
            this.showConversationsList(conversations, `Conversations using framework: ${framework}`);
        }
    }

    async showProjectConversations(project) {
        const response = await fetch(`${this.backendUrl}/api/search?project=${encodeURIComponent(project)}`);
        if (response.ok) {
            const conversations = await response.json();
            this.showConversationsList(conversations, `Conversations in project: ${project}`);
        }
    }

    async showDayConversations(date) {
        const response = await fetch(`${this.backendUrl}/api/conversations`);
        if (response.ok) {
            const allConversations = await response.json();
            const dayConversations = allConversations.filter(conv => {
                const convDate = new Date(conv.timestamp).toISOString().split('T')[0];
                return convDate === date;
            });
            this.showConversationsList(dayConversations, `Conversations on ${date}`);
        }
    }

    showConversationsList(conversations, title) {
        // Create modal to show conversations
        const modal = document.createElement('div');
        modal.className = 'modal';
        
        const content = document.createElement('div');
        content.className = 'modal-content';
        
        let html = `
            <div class="modal-header">
                <h2 class="modal-title">${title}</h2>
            </div>`;
        
        if (conversations.length === 0) {
            html += '<p>No conversations found.</p>';
        } else {
            html += '<div style="display: flex; flex-direction: column; gap: 10px;">';
            conversations.forEach(conv => {
                html += `
                    <div class="card" style="cursor: pointer;">
                        <div style="display: flex; justify-content: space-between; align-items: start; margin-bottom: 5px;">
                            <strong style="color: var(--text-primary);">${conv.name}</strong>
                            <span style="font-size: 12px; color: var(--text-secondary);">${new Date(conv.timestamp).toLocaleDateString()}</span>
                        </div>
                        <div style="font-size: 12px; color: var(--text-tertiary); margin-bottom: 5px;">ID: ${conv.id}</div>
                        <div style="font-size: 13px; color: var(--text-secondary);">${conv.preview}</div>
                        <div style="display: flex; gap: 10px; margin-top: 10px;">
                            <span class="badge badge-primary">${conv.project}</span>
                            <span class="badge badge-warning">$${conv.total_cost_usd.toFixed(3)}</span>
                            <span class="badge">${conv.message_count} messages</span>
                        </div>
                    </div>
                `;
            });
            html += '</div>';
        }
        
        html += `
            <button onclick="this.parentElement.parentElement.remove()" class="btn" style="margin-top: 20px;">
                Close
            </button>
        `;
        
        content.innerHTML = html;
        modal.appendChild(content);
        document.body.appendChild(modal);
        
        // Close on background click
        modal.addEventListener('click', (e) => {
            if (e.target === modal) {
                modal.remove();
            }
        });
    }

}

// Initialize dashboard when DOM is loaded
let dashboard;
document.addEventListener('DOMContentLoaded', () => {
    dashboard = new UnifiedDashboard();
});